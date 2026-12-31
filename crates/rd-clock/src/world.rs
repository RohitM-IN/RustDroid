//! Clocks of other places. Only places that keep one time all year are offered, as the system
//! has no rules for summer time.

/// Name, and minutes ahead of UTC, by name. New places go at the end of what is kept, so
/// cities are kept by name.
pub(super) const CITIES: [(&str, i32); 30] = [
    ("Abidjan", 0),
    ("Abu Dhabi", 240),
    ("Accra", 0),
    ("Addis Ababa", 180),
    ("Aden", 180),
    ("Algiers", 60),
    ("Bangkok", 420),
    ("Bogota", -300),
    ("Buenos Aires", -180),
    ("Caracas", -240),
    ("Dhaka", 360),
    ("Dubai", 240),
    ("Hong Kong", 480),
    ("Honolulu", -600),
    ("Jakarta", 420),
    ("Karachi", 300),
    ("Kathmandu", 345),
    ("Lagos", 60),
    ("Lima", -300),
    ("Manila", 480),
    ("Mexico City", -360),
    ("Moscow", 180),
    ("Nairobi", 180),
    ("New Delhi", 330),
    ("Panama", -300),
    ("Reykjavik", 0),
    ("Riyadh", 180),
    ("Seoul", 540),
    ("Singapore", 480),
    ("Tokyo", 540),
];
