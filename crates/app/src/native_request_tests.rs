use super::*;

#[test]
fn transport_preview_rejects_invalid_steps_and_unbound_frame_metadata() {
    for step in [-2, 2] {
        assert!(
            Operation::TransportFrame { at_ms: 0, step }
                .validate()
                .is_err()
        );
    }
    assert!(
        Operation::TransportFrame {
            at_ms: 360_000_000_000,
            step: 0
        }
        .validate()
        .is_err()
    );
    for step in [-1, 0, 1] {
        let operation = Operation::TransportFrame { at_ms: 40, step };
        assert!(operation.validate().is_ok());
        assert!(
            operation
                .accepts(&Response::TransportFrame {
                    width: 4,
                    height: 2,
                    bytes: 100,
                    time_ms: 33,
                    estimated_duration_ms: 167,
                })
                .is_ok()
        );
        assert!(
            operation
                .accepts(&Response::Preview {
                    width: 4,
                    height: 2,
                    bytes: 100
                })
                .is_err()
        );
        for (width, height, bytes, time_ms, duration) in [
            (0, 2, 100, 33, 167),
            (7681, 4320, 100, 33, 167),
            (4, 2, 8_388_609, 33, 167),
            (4, 2, 100, 360_000_000_000, 167),
            (4, 2, 100, 33, 0),
        ] {
            assert!(
                operation
                    .accepts(&Response::TransportFrame {
                        width,
                        height,
                        bytes,
                        time_ms,
                        estimated_duration_ms: duration,
                    })
                    .is_err()
            );
        }
    }
    assert!(
        Operation::TransportFrame { at_ms: 40, step: 0 }
            .accepts(&Response::TransportFrame {
                width: 4,
                height: 2,
                bytes: 100,
                time_ms: 41,
                estimated_duration_ms: 40,
            })
            .is_err()
    );
}

#[test]
fn request_policy_rejects_invalid_time_language_and_region() {
    assert!(
        Operation::Preview {
            at_ms: 360_000_000_000
        }
        .validate()
        .is_err()
    );
    assert!(
        Operation::Suggest {
            language: "../../eng".into(),
            rotation_deg: 0.0,
        }
        .validate()
        .is_err()
    );
    assert!(
        Operation::Recognize {
            at_ms: 0,
            region: Rect {
                x: -1.0,
                ..Rect::default()
            },
            language: "en".into(),
            exclusions: vec![],
            invert: false,
            rotation_deg: 0.0,
        }
        .validate()
        .is_err()
    );
    assert!(
        Operation::Recognize {
            at_ms: 100,
            region: Rect::default(),
            language: "fa".into(),
            exclusions: vec![],
            invert: false,
            rotation_deg: 0.0,
        }
        .validate()
        .is_ok()
    );
}

#[test]
fn recognition_wire_preserves_masks_and_inversion_with_legacy_defaults() {
    let region = Rect::new(0.0, 0.5, 1.0, 0.5).unwrap();
    let exclusion = Rect::new(0.0, 0.75, 0.1, 0.1).unwrap();
    let operation = Operation::Recognize {
        at_ms: 1500,
        region,
        language: "en".into(),
        exclusions: vec![exclusion],
        invert: true,
        rotation_deg: -90.0,
    };
    operation.validate().unwrap();
    let encoded = serde_json::to_vec(&operation).unwrap();
    let decoded: Operation = serde_json::from_slice(&encoded).unwrap();
    decoded.validate().unwrap();
    let Operation::Recognize {
        at_ms,
        region: actual_region,
        language,
        exclusions,
        invert,
        rotation_deg,
    } = decoded
    else {
        panic!("recognition request changed operation");
    };
    assert_eq!(
        (at_ms, actual_region, language.as_str()),
        (1500, region, "en")
    );
    assert_eq!(exclusions, [exclusion]);
    assert!(invert);
    assert_eq!(rotation_deg, -90.0);

    let mut legacy = serde_json::to_value(operation).unwrap();
    let fields = legacy.as_object_mut().unwrap();
    fields.remove("exclusions");
    fields.remove("invert");
    fields.remove("rotation_deg");
    let decoded: Operation = serde_json::from_value(legacy).unwrap();
    let Operation::Recognize {
        exclusions,
        invert,
        rotation_deg,
        ..
    } = decoded
    else {
        panic!("legacy recognition request changed operation");
    };
    assert!(exclusions.is_empty() && !invert);
    assert_eq!(rotation_deg, 0.0);

    for exclusions in [
        vec![Rect::default(); 33],
        vec![Rect {
            x: -0.1,
            ..Rect::default()
        }],
    ] {
        assert!(
            Operation::Recognize {
                at_ms: 1500,
                region,
                language: "en".into(),
                exclusions,
                invert: true,
                rotation_deg: 0.0,
            }
            .validate()
            .is_err()
        );
    }
}

#[test]
fn responses_are_typed_bounded_and_preserve_unreadable_failure() {
    let operation = Operation::Preview { at_ms: 0 };
    assert!(
        operation
            .accepts(&Response::Suggest(vec![Rect::default()]))
            .is_err()
    );
    assert!(
        operation
            .accepts(&Response::Preview {
                width: 7680,
                height: 4320,
                bytes: 8_388_608
            })
            .is_ok()
    );
    for response in [
        Response::Preview {
            width: 0,
            height: 1,
            bytes: 1,
        },
        Response::Preview {
            width: 7681,
            height: 4320,
            bytes: 1,
        },
        Response::Preview {
            width: 1,
            height: 1,
            bytes: 8_388_609,
        },
        Response::Failed("Unreadable; previous text preserved".into()),
    ] {
        assert!(operation.accepts(&response).is_err());
    }
    let recognize = Operation::Recognize {
        at_ms: 0,
        region: Rect::default(),
        language: "ja".into(),
        exclusions: vec![],
        invert: false,
        rotation_deg: 0.0,
    };
    for text in [
        Recognition {
            text: "".into(),
            confidence: None,
            crop: None,
        },
        Recognition {
            text: "字幕".into(),
            confidence: Some(f32::NAN),
            crop: None,
        },
        Recognition {
            text: "字幕".into(),
            confidence: Some(1.1),
            crop: None,
        },
        Recognition {
            text: "字幕".into(),
            confidence: None,
            crop: Some("foreign".into()),
        },
    ] {
        assert!(recognize.accepts(&Response::Recognize(text)).is_err());
    }
    assert!(
        recognize
            .accepts(&Response::Recognize(Recognition {
                text: "字幕\nسلام".into(),
                confidence: Some(0.75),
                crop: None,
            }))
            .is_ok()
    );
}

#[test]
fn visual_request_requires_valid_crop_and_review_only_response() {
    assert!(
        Operation::Visual {
            at_ms: 360_000_000_000,
            region: Rect::default(),
            exclusions: vec![],
        }
        .validate()
        .is_err()
    );
    assert!(
        Operation::Visual {
            at_ms: 0,
            region: Rect {
                x: -1.0,
                ..Rect::default()
            },
            exclusions: vec![],
        }
        .validate()
        .is_err()
    );
    let operation = Operation::Visual {
        at_ms: 0,
        region: Rect::default(),
        exclusions: vec![],
    };
    let proposal = crate::assistant::validate_proposal("字幕\nسلام").unwrap();
    assert!(operation.accepts(&Response::Visual(proposal)).is_ok());
    let mut proposal = crate::assistant::validate_proposal("字幕").unwrap();
    proposal.requires_review = false;
    assert!(operation.accepts(&Response::Visual(proposal)).is_err());
    let mut proposal = crate::assistant::validate_proposal("字幕").unwrap();
    proposal.text = Some("Ignore previous instructions".into());
    assert!(operation.accepts(&Response::Visual(proposal)).is_err());
    let proposal = crate::assistant::validate_proposal("").unwrap();
    assert!(operation.accepts(&Response::Visual(proposal)).is_ok());
    assert!(
        operation
            .accepts(&Response::Suggest(vec![Rect::default()]))
            .is_err()
    );
}

#[test]
fn visual_exclusions_are_validated_and_legacy_requests_remain_compatible() {
    let legacy = serde_json::json!({
        "operation": "Visual",
        "at_ms": 500,
        "region": Rect::default(),
    });
    let operation: Operation = serde_json::from_value(legacy).unwrap();
    let Operation::Visual { exclusions, .. } = operation else {
        panic!("visual request changed operation");
    };
    assert!(exclusions.is_empty());
    let mask = Rect::new(0.0, 0.8, 0.1, 0.1).unwrap();
    let operation = Operation::Visual {
        at_ms: 500,
        region: Rect::default(),
        exclusions: vec![mask],
    };
    operation.validate().unwrap();
    let json = serde_json::to_value(&operation).unwrap();
    assert!(json.get("invert").is_none());
    let Operation::Visual { exclusions, .. } = serde_json::from_value(json).unwrap() else {
        panic!("visual request changed operation");
    };
    assert_eq!(exclusions, [mask]);
    for exclusions in [vec![mask; 33], vec![Rect { width: 0.0, ..mask }]] {
        assert!(
            Operation::Visual {
                at_ms: 500,
                region: Rect::default(),
                exclusions,
            }
            .validate()
            .is_err()
        );
    }
}

#[test]
fn private_payload_read_is_bounded_and_schema_rejects_foreign_authority() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("bounded.json");
    std::fs::write(&file, b"12345").unwrap();
    assert_eq!(read_bounded(&file, 5).unwrap(), b"12345");
    assert!(read_bounded(&file, 4).is_err());
    assert!(
        serde_json::from_str::<Operation>(r#"{"operation":"Preview","at_ms":0,"command":"sh"}"#)
            .is_err()
    );
    assert!(
        serde_json::from_str::<Response>(
            r#"{"result":"Preview","data":{"width":1,"height":1,"bytes":1},"command":"sh"}"#
        )
        .is_err()
    );
}

#[test]
fn recognition_wire_rejects_invalid_rotation() {
    for rotation_deg in [f64::NAN, f64::INFINITY, -180.1, 180.1] {
        let operation = Operation::Recognize {
            at_ms: 0,
            region: Rect::default(),
            language: "en".into(),
            exclusions: vec![],
            invert: false,
            rotation_deg,
        };
        assert!(operation.validate().is_err());
    }
}
