//! Pruebas simbólicas Kani sobre límites físicos, clasificación de actuadores,
//! CRC-8 y cálculo de reconexión de SmartPot-DataGenerator (`#![deny(unsafe_code)]`).

use std::time::Duration;

use crate::device::{calc_crc8, reconnect_delay};
use crate::domain::actuator::Actuator;
use crate::domain::limits;

#[kani::proof]
#[kani::unwind(16)]
fn prove_limits_clamp_stays_within_bounds() {
    let v: f64 = kani::any();
    kani::assume(v.is_finite());
    let name = match kani::any::<u8>() % 9 {
        0 => "temperature",
        1 => "humidity",
        2 => "brightness",
        3 => "ph",
        4 => "tds",
        5 => "soilMoisture",
        6 => "soil_moisture",
        7 => "atmosphere",
        _ => "unknown",
    };
    let (lo, hi) = limits::get_limits(name);
    let clamped = limits::clamp(name, v);
    assert!(clamped >= lo && clamped <= hi);
}

#[kani::proof]
#[kani::unwind(10)]
fn prove_calc_crc8_panic_free() {
    let data: [u8; 8] = kani::any();
    assert_eq!(calc_crc8(&data), calc_crc8(&data));
}

#[kani::proof]
fn prove_reconnect_delay_bounded_and_panic_free() {
    let attempt: u32 = kani::any();
    let jitter: f64 = kani::any();
    let delay = reconnect_delay(attempt, jitter);
    assert!(delay >= Duration::from_secs(1));
    assert!(delay <= Duration::from_secs(75));
}

#[kani::proof]
fn prove_actuator_doser_classification_exact() {
    let act = match kani::any::<u8>() % 6 {
        0 => Actuator::WaterPump,
        1 => Actuator::UvLight,
        2 => Actuator::Fan,
        3 => Actuator::Humidifier,
        4 => Actuator::NutrientDoser,
        _ => Actuator::PhDoser,
    };
    assert_eq!(
        act.is_doser(),
        matches!(act, Actuator::NutrientDoser | Actuator::PhDoser)
    );
    assert!(!act.as_str().is_empty());
    assert!(!act.description().is_empty());
}
