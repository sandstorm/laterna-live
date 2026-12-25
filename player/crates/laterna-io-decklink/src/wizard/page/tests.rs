use laterna_core::api::wizard::WizardAnswer;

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
        let (mut steps, mut results) = (vec![], 0);
        let finished = page_with(&mut card, Some(&out), None, &mut |question| {
            let screen = match question {
                WizardQuestion::Pick(screen) => screen,
                WizardQuestion::Result { result } => {
                    assert_eq!((result.switched, result.goal.as_str(), result.checked), (true, "synced", true), "{:?}", result);
                    assert_eq!(result.outputs.len(), 1);
                    assert!(result.outputs[0].decklink.to_string().ends_with(":1080p25:fillkey"), "{:?}", result);
                    results += 1;
                    return if cancel { Err("cancelled".into()) } else { Ok(WizardAnswer::OnAir { me: "A".into(), feed: "dsks".into() }) };
                }
            };
            let pick = match screen.prompt.as_str() {
                "Format:" => screen.items.iter().position(|item| item.label == "1080p25").unwrap(),
                _ => screen.initial,
            };
            if steps.last() != Some(&screen.step) {
                steps.push(screen.step);
            }
            Ok(WizardAnswer::Pick { pick })
        });
        assert_eq!((steps.len(), results), (5, 1), "{:?}", steps);
        if cancel {
            assert!(finished.unwrap_err().contains("switched back"));
            assert_eq!(card.profile().as_deref(), Some("4dhd"));
        } else {
            assert_eq!(finished, Ok(()));
            assert_eq!(card.profile().as_deref(), Some("2dfd"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
