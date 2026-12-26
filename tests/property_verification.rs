//! Pruebas basadas en propiedades (`proptest`) sobre validación de comandos,
//! límites de sensores y contrato binario compacto v2 en SmartPot-DataGenerator.

use std::collections::HashMap;
use std::sync::Arc;

use proptest::prelude::*;
use serde_json::json;
use smartpot_datagenerator::device::{
    calc_crc8, encode_compact_binary, reconnect_delay, SimulatedDevice, COMPACT_V2_SIZE,
};
use smartpot_datagenerator::domain::environment::Environment;
use smartpot_datagenerator::domain::limits;
use tokio::sync::RwLock;

fn arb_opt_f64() -> impl Strategy<Value = Option<f64>> {
    prop_oneof![
        Just(None),
        Just(Some(f64::NAN)),
        Just(Some(f64::INFINITY)),
        Just(Some(f64::NEG_INFINITY)),
        (-100_000.0f64..300_000.0f64).prop_map(Some),
    ]
}

proptest! {
    #[test]
    fn invalid_duration_outside_1_to_3600_always_yields_failed_ack(
        bad_secs in prop_oneof![
            -10_000i64..=0i64,
            3601i64..=100_000i64,
        ],
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let ack = rt.block_on(async {
            let env = Arc::new(RwLock::new(Environment::new("LETTUCE", None, 0.0)));
            let last = Arc::new(RwLock::new(None));
            let payload = json!({
                "id": "cmd-bad-dur",
                "actuator": "WATER_PUMP",
                "action": "ACTIVATE",
                "durationSeconds": bad_secs,
            })
            .to_string();
            SimulatedDevice::process_command(&payload, 1000.0, &env, &last, "crop-1").await
        });
        let ack = ack.expect("well-formed id must produce FAILED ACK");
        prop_assert_eq!(ack.status, "FAILED");
    }

    #[test]
    fn compact_v2_encoder_matches_iot_contract_without_panicking(
        temp in arb_opt_f64(),
        hum in arb_opt_f64(),
        bright in arb_opt_f64(),
        ph in arb_opt_f64(),
        tds in arb_opt_f64(),
        atmo in arb_opt_f64(),
        soil in arb_opt_f64(),
        seq in any::<u16>(),
        now in -1000.0f64..2_000_000_000.0f64,
    ) {
        let mut reading = HashMap::new();
        for (k, v) in [
            ("temperature", temp),
            ("humidity", hum),
            ("brightness", bright),
            ("ph", ph),
            ("tds", tds),
            ("atmosphere", atmo),
            ("soilMoisture", soil),
        ] {
            if let Some(val) = v {
                reading.insert(k.to_string(), val);
            }
        }
        let pkt = encode_compact_binary(&reading, seq, now);
        prop_assert_eq!(pkt.len(), COMPACT_V2_SIZE);
        prop_assert_eq!(pkt[0], 0x50);
        prop_assert_eq!(pkt[1], 0x02);
        prop_assert_eq!(u16::from_be_bytes([pkt[2], pkt[3]]), seq);
        prop_assert_eq!(pkt[COMPACT_V2_SIZE - 1], calc_crc8(&pkt[..COMPACT_V2_SIZE - 1]));

        let mask = u16::from_be_bytes([pkt[8], pkt[9]]);
        prop_assert_eq!(mask & !0x007F, 0);
        if mask & (1 << 0) != 0 {
            let t = i16::from_be_bytes([pkt[10], pkt[11]]) as f64 / 100.0;
            prop_assert!((-20.0..=60.0).contains(&t));
        } else {
            prop_assert_eq!(&pkt[10..12], &[0, 0]);
        }
        if mask & (1 << 3) != 0 {
            let ph_val = u16::from_be_bytes([pkt[18], pkt[19]]) as f64 / 100.0;
            prop_assert!((0.0..=14.0).contains(&ph_val));
        } else {
            prop_assert_eq!(&pkt[18..20], &[0, 0]);
        }
    }

    #[test]
    fn limits_clamp_and_reconnect_delay_stay_bounded(
        val in -1e12f64..1e12f64,
        attempt in any::<u32>(),
        jitter in prop_oneof![-10.0f64..10.0f64, Just(f64::NAN), Just(f64::INFINITY)],
    ) {
        for name in ["temperature", "humidity", "brightness", "ph", "tds", "soilMoisture", "atmosphere"] {
            let (lo, hi) = limits::get_limits(name);
            let c = limits::clamp(name, val);
            prop_assert!(c >= lo && c <= hi);
        }
        let delay = reconnect_delay(attempt, jitter);
        prop_assert!(delay.as_secs() >= 1 && delay.as_secs() <= 75);
    }
}
