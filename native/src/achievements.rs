//! Achievements. The conditions live here, apart from Steam, so they work (and are tested) in every build. Unlocked ones are
//! kept in the settings file; the Steam build also tells Steam. The ids are the "API names" to create in the Steamworks site
//! (see steam/ACHIEVEMENTS.md).

pub struct Def { pub id: &'static str, pub title: &'static str, pub text: &'static str }

pub const ALL: [Def; 9] = [
    Def { id: "FIRST_FLIGHT", title: "First flight", text: "Take off and get airborne." },
    Def { id: "SMOOTH_LANDING", title: "Smooth landing", text: "Touch down gently, under 150 feet per minute." },
    Def { id: "GREASER", title: "Greaser", text: "Touch down so softly you barely notice: under 60 feet per minute." },
    Def { id: "ON_THE_LINE", title: "On the line", text: "Land within 3 metres of the runway centreline, past the threshold." },
    Def { id: "NIGHT_LANDING", title: "Night landing", text: "Land at night." },
    Def { id: "ALL_AIRCRAFT", title: "Hangar full", text: "Take off in every aircraft." },
    Def { id: "LONG_HAUL", title: "Long haul", text: "Fly 100 kilometres in one flight." },
    Def { id: "HIGH_FLYER", title: "High flyer", text: "Climb above 30,000 feet." },
    Def { id: "AIRPORT_HOPPER", title: "Airport hopper", text: "Land at 5 different airports." },
];

pub fn def(id: &str) -> Option<&'static Def> { ALL.iter().find(|d| d.id == id) }

#[derive(Default)]
pub struct Achievements {
    pub done: Vec<String>,
    flown: Vec<usize>,
    airports: Vec<String>,
    airborne: bool,
    dist_m: f64,
    newly: Vec<&'static Def>,
    pub planes: usize,
}

impl Achievements {
    pub fn new(done: Vec<String>, flown: Vec<usize>, airports: Vec<String>, planes: usize) -> Achievements {
        Achievements { done, flown, airports, planes, ..Default::default() }
    }
    pub fn has(&self, id: &str) -> bool { self.done.iter().any(|d| d == id) }
    fn unlock(&mut self, id: &str) {
        if self.has(id) { return; }
        if let Some(d) = def(id) { self.done.push(id.to_string()); self.newly.push(d); }
    }
    pub fn take_new(&mut self) -> Vec<&'static Def> { std::mem::take(&mut self.newly) }
    pub fn flown(&self) -> &[usize] { &self.flown }
    pub fn airports(&self) -> &[String] { &self.airports }

    /// a new flight starts (menu, restart, another plane)
    pub fn new_flight(&mut self) { self.airborne = false; self.dist_m = 0.0; }

    /// every frame while flying
    pub fn tick(&mut self, plane: usize, on_ground: bool, agl_m: f64, gs_ms: f64, alt_ft: f64, dt: f64) {
        if !on_ground && agl_m > 15.0 && gs_ms > 25.0 {
            if !self.airborne {
                self.airborne = true;
                self.unlock("FIRST_FLIGHT");
                if !self.flown.contains(&plane) { self.flown.push(plane); }
                if self.planes > 0 && (0..self.planes).all(|p| self.flown.contains(&p)) { self.unlock("ALL_AIRCRAFT"); }
            }
        }
        if self.airborne && !on_ground { self.dist_m += gs_ms * dt; if self.dist_m >= 100_000.0 { self.unlock("LONG_HAUL"); } }
        if alt_ft > 30_000.0 { self.unlock("HIGH_FLYER"); }
    }

    /// at the moment of touchdown. `centre_m` is how far from the runway centreline, `past_m` how far past the threshold
    /// (only when it landed on a runway).
    pub fn touchdown(&mut self, fpm: f64, on_runway: Option<(f64, f64)>, night: bool, airport: &str) {
        if !self.airborne { return; } // a bounce on the ground does not count
        if fpm < 150.0 { self.unlock("SMOOTH_LANDING"); }
        if fpm < 60.0 { self.unlock("GREASER"); }
        if night { self.unlock("NIGHT_LANDING"); }
        if let Some((centre, past)) = on_runway { if centre.abs() < 3.0 && past > 0.0 { self.unlock("ON_THE_LINE"); } }
        if !airport.is_empty() && !self.airports.iter().any(|a| a == airport) { self.airports.push(airport.to_string()); }
        if self.airports.len() >= 5 { self.unlock("AIRPORT_HOPPER"); }
        self.airborne = false; // the next take-off counts again
        self.dist_m = 0.0;
    }
}

/// is the sun down at this hour of the day (the world's clock)
pub fn is_night(hour: f64) -> bool { !(5.5..20.5).contains(&hour.rem_euclid(24.0)) }

#[cfg(test)]
mod tests {
    use super::*;
    fn fly(a: &mut Achievements, plane: usize) { a.tick(plane, false, 100.0, 60.0, 400.0, 0.1); }

    #[test]
    fn every_achievement_has_a_unique_id_and_text() {
        for (i, d) in ALL.iter().enumerate() {
            assert!(!d.title.is_empty() && !d.text.is_empty());
            assert!(d.id.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
            assert!(ALL.iter().skip(i + 1).all(|e| e.id != d.id));
        }
    }
    #[test]
    fn first_flight_needs_to_leave_the_ground() {
        let mut a = Achievements::new(vec![], vec![], vec![], 4);
        a.tick(0, true, 0.0, 60.0, 0.0, 0.1);
        a.tick(0, false, 5.0, 60.0, 0.0, 0.1);
        assert!(a.take_new().is_empty());
        fly(&mut a, 0);
        assert_eq!(a.take_new().iter().map(|d| d.id).collect::<Vec<_>>(), ["FIRST_FLIGHT"]);
        fly(&mut a, 0);
        assert!(a.take_new().is_empty(), "only once");
    }
    #[test]
    fn landings_are_graded() {
        let mut a = Achievements::new(vec![], vec![], vec![], 4);
        fly(&mut a, 0); a.take_new();
        a.touchdown(40.0, Some((1.0, 200.0)), true, "LSZH");
        let ids: Vec<_> = a.take_new().iter().map(|d| d.id).collect();
        for want in ["SMOOTH_LANDING", "GREASER", "NIGHT_LANDING", "ON_THE_LINE"] { assert!(ids.contains(&want), "{want} in {ids:?}"); }
        // too far off the line and before the threshold
        let mut b = Achievements::new(vec![], vec![], vec![], 4);
        fly(&mut b, 0); b.take_new();
        b.touchdown(200.0, Some((8.0, 100.0)), false, "LSZH");
        assert!(b.take_new().is_empty());
    }
    #[test]
    fn a_bounce_on_the_ground_does_not_count_as_a_landing() {
        let mut a = Achievements::new(vec![], vec![], vec![], 4);
        a.touchdown(10.0, None, false, "LSZH");
        assert!(a.take_new().is_empty());
    }
    #[test]
    fn all_aircraft_and_airports_add_up() {
        let mut a = Achievements::new(vec![], vec![], vec![], 4);
        for p in 0..4 { fly(&mut a, p); a.touchdown(300.0, None, false, ["LSZH", "LSGG", "EGLL", "KJFK"][p]); }
        assert!(a.has("ALL_AIRCRAFT") && !a.has("AIRPORT_HOPPER"));
        fly(&mut a, 0); a.touchdown(300.0, None, false, "KSFO");
        assert!(a.has("AIRPORT_HOPPER"));
        assert_eq!(a.airports().len(), 5);
    }
    #[test]
    fn distance_and_height() {
        let mut a = Achievements::new(vec![], vec![], vec![], 4);
        for _ in 0..1700 { a.tick(0, false, 3000.0, 60.0, 32000.0, 1.0); }
        assert!(a.has("LONG_HAUL") && a.has("HIGH_FLYER"));
    }
    #[test]
    fn nights() { assert!(is_night(2.0) && is_night(22.0) && !is_night(12.0) && is_night(25.0)); }
}
