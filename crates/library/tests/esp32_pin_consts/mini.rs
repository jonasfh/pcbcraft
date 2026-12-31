// Land-pattern dimensions read from Figure 11-1 on page 45 of the module datasheet.

pub const MINI_LAND_DRAWING: &str =
    "Figure 11-1 ESP32-S3-MINI-1 Recommended PCB Land Pattern, page 45";
pub const MINI_BODY_LENGTH_MM: f64 = 20.5;
pub const MINI_BODY_WIDTH_MM: f64 = 15.4;
pub const MINI_HALF_WIDTH_MM: f64 = 7.7;
pub const MINI_BODY_OFFSET_Y_MM: f64 = -2.5;
pub const MINI_ANTENNA_ZONE_MM: f64 = 5.05;
pub const MINI_KEEPOUT_X_MIN_MM: f64 = -MINI_HALF_WIDTH_MM;
pub const MINI_KEEPOUT_X_MAX_MM: f64 = MINI_HALF_WIDTH_MM;
pub const MINI_KEEPOUT_Y_MIN_MM: f64 = -12.75;
pub const MINI_KEEPOUT_Y_MAX_MM: f64 = -7.7;
pub const MINI_BODY_TOP_Y_MM: f64 = MINI_KEEPOUT_Y_MIN_MM;
pub const MINI_BODY_BOTTOM_Y_MM: f64 = 7.75;
pub const MINI_EXPOSED_WIDTH_MM: f64 = 3.7;
pub const MINI_EXPOSED_LENGTH_MM: f64 = 3.7;
