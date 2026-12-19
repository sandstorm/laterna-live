use serde_json::json;

use super::*;

/// Through all questions as a UI answers them, with a simulated card that has to be switched for the keyer;
/// cancelled at the end, it is switched back.
#[test]
fn asks_the_page() {
    let dir = std::env::temp_dir().join(format!("cn-setup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.to_string_lossy().into_owned();
    for cancel in [false, true] {
        let mut card = Card::Sim { profile: "4dhd".into(), empty: false };
        let mut steps = vec![];
        let r = page_with(&mut card, Some(&out), None, &mut |q| {
            // every question is one laterna-core knows
            serde_json::from_value::<laterna_core::api::wizard::WizardQuestion>(q.clone()).unwrap();
            if let Some(r) = q.get("result") {
                assert_eq!((&r["switched"], &r["goal"], &r["checked"]), (&json!(true), &json!("synced"), &json!(true)), "{}", r);
                assert_eq!(r["outputs"].as_array().unwrap().len(), 1);
                assert!(r["outputs"][0]["decklink"].as_str().unwrap().ends_with(":1080p25:fillkey"), "{}", r);
                return if cancel { Err("cancelled".into()) } else { Ok(json!({"me": "A", "feed": "dsks"})) };
            }
            let step = q["step"].as_str().unwrap().to_string();
            if steps.last() != Some(&step) {
                steps.push(step);
            }
            let pick = match q["prompt"].as_str().unwrap() {
                "Format:" => q["items"].as_array().unwrap().iter().position(|i| i["label"] == "1080p25").unwrap() as u64,
                _ => q["initial"].as_u64().unwrap(),
            };
            Ok(json!({"pick": pick}))
        });
        assert_eq!(steps.len(), 5, "{:?}", steps);
        if cancel {
            assert!(r.unwrap_err().contains("switched back"));
            assert_eq!(card.profile().as_deref(), Some("4dhd"));
        } else {
            assert_eq!(r.unwrap()["me"], "A");
            assert_eq!(card.profile().as_deref(), Some("2dfd"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
