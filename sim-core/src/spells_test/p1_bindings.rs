//! P1.1a: use the authored spells as fixtures. Mutations stay in this test process.
use super::*;
use crate::graph::EventIndex;

fn shipped(key: &str, slot: usize) -> Ability {
    let c = read_catalog(PACK).unwrap();
    c.kits.into_iter().find(|k| k.key == key).unwrap().spells[slot].clone()
}

fn rule<'a>(s: &'a mut Ability, key: &str) -> &'a mut EffectDefinition {
    s.effects.iter_mut().find(|e| e.key == key).unwrap()
}

#[test]
fn recast_only_ends_the_callers_field_even_when_both_keys_and_points_match() {
    let mut cfg = Config::combat_fixture(27);
    cfg.roster[9] = Champion::Lux;
    let mut w = game_with_config(cfg);
    let first = at_pos(&mut w, 8, 0., 0.);
    let second = at_pos(&mut w, 9, 0., 150.);
    let victim = at_pos(&mut w, 0, 400., 0.);
    for seat in [8, 9] {
        aim(&mut w, seat, Slot::E, 400., 0.);
    }
    go(&mut w, 28);
    assert_eq!(w.s.magic.areas.len(), 2);
    for (seat, owner) in [(8, first), (9, second)] {
        aim(&mut w, seat, Slot::E, 400., 0.);
        go(&mut w, 1);
        let hits: Vec<_> = w.trace().iter().filter(|h| h.target == victim).collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].source, owner);
        if seat == 8 {
            assert_eq!(w.s.magic.areas.len(), 1);
            assert_eq!(w.s.magic.areas[0].spell.owner, second);
        }
    }
    assert!(w.s.magic.areas.is_empty());
}

#[test]
fn one_bad_event_in_a_union_is_an_error_at_that_event() {
    let mut q = shipped("lux", 1);
    for pos in 0..=1 {
        let r = rule(&mut q, "root");
        r.triggers = vec![Trigger::OnProjectileHit];
        r.triggers.insert(pos, Trigger::OnHit);
        let err = EventIndex::compile(&q.effects).unwrap_err();
        for field in ["root", "launch", "OnHit", &format!("triggers[{pos}]")] {
            assert!(err.contains(field), "{err}");
        }
    }
}

#[test]
fn target_ref_cannot_consume_an_unrelated_operation() {
    let mut e = shipped("lux", 3);
    rule(&mut e, "detonate").target = definitions::Recipient::Ref("damage".into());
    let error = EventIndex::compile(&e.effects).unwrap_err();
    for token in ["detonate", "target.ref", "damage", "CreateArea"] {
        assert!(error.contains(token), "{error}");
    }
    assert!(!e.valid("lux", 3));
}

#[test]
fn damage_cannot_read_its_own_unresolved_loss_but_contact_control_can() {
    let mut q = shipped("lux", 1);
    rule(&mut q, "root").conditions = vec![Condition::Hero, Condition::HealthLost];
    assert!(q.valid("lux", 1));
    rule(&mut q, "damage").conditions = vec![Condition::HealthLost];
    assert!(!q.valid("lux", 1));
    let err = EventIndex::compile(&q.effects).unwrap_err();
    assert!(
        err.contains("damage") && err.contains("conditions[0]") && err.contains("HealthLost"),
        "{err}"
    );
}

#[test]
fn a_passive_takedown_heal_cannot_silently_ignore_another_slots_window() {
    let mut p = shipped("ahri", 0);
    let mut r = shipped("ahri", 4);
    rule(&mut p, "champion_essence").conditions = rule(&mut r, "extra_cast").conditions.clone();
    assert!(!p.valid("ahri", 0));
}

#[test]
fn unsupported_area_geometry_must_not_be_accepted_as_circle() {
    for (key, slot) in [("lux", 3), ("morgana", 2)] {
        let mut s = shipped(key, slot);
        s.area_mut().unwrap().shape = Shape::Cone;
        assert!(!s.valid(key, slot), "{key}");
    }
}

#[test]
fn no_return_pass_on_a_one_way_projectile() {
    let mut s = shipped("lux", 1);
    s.projectile_mut().unwrap().interception = definitions::InterceptPass::Returning;
    assert!(!s.valid("lux", 1));
    let mut returning = shipped("ahri", 1);
    returning.projectile_mut().unwrap().interception = definitions::InterceptPass::Returning;
    assert!(returning.valid("ahri", 1));
}

#[test]
fn each_trigger_must_supply_conditions_even_when_another_tag_would_suffice() {
    let mut e = shipped("lux", 3);
    for bad in 0..=1 {
        let damage = rule(&mut e, "damage");
        damage.triggers = vec![Trigger::OnAreaEnd];
        damage.triggers.insert(bad, Trigger::OnAreaStart);
        let err = EventIndex::compile(&e.effects).unwrap_err();
        assert!(
            err.contains("EndReasonIn") && err.contains(&format!("triggers[{bad}]")),
            "{err}"
        );
    }
}

#[test]
fn ground_arrival_does_not_supply_a_hit_target() {
    let mut e = shipped("lux", 3);
    rule(&mut e, "field").target = definitions::Recipient::HitTarget;
    let err = EventIndex::compile(&e.effects).unwrap_err();
    assert!(
        err.contains("HitTarget") && err.contains("OnProjectileArrival"),
        "{err}"
    );
}

#[test]
fn operation_diagnostic_includes_source_file_coordinates() {
    let mut e = shipped("lux", 3);
    e.area_mut().unwrap().shape = Shape::Cone;
    let err = e.validate("lux", 3).unwrap_err();
    for token in ["lux.E", "field", "basic_effects[0]", "shape", "Cone"] {
        assert!(err.contains(token), "{err}");
    }
    let mut q = shipped("lux", 1);
    rule(&mut q, "damage")
        .conditions
        .push(Condition::HealthLost);
    let err = q.validate("lux", 1).unwrap_err();
    for token in [
        "lux.Q",
        "damage",
        "conditions[0]",
        "HealthLost",
        "OnProjectileHit",
    ] {
        assert!(err.contains(token), "{err}");
    }
}

#[test]
fn attack_filters_cannot_be_attached_to_a_point_cast() {
    let mut e = shipped("lux", 3);
    rule(&mut e, "launch").conditions.push(Condition::Hero);
    let err = e.validate("lux", 3).unwrap_err();
    for token in ["lux.E", "launch", "conditions[0]", "Hero"] {
        assert!(err.contains(token), "{err}");
    }
}

#[test]
fn old_plan_rejected_parameters_must_also_explain_which_rule_failed() {
    let mut e = shipped("lux", 3);
    e.projectile_mut().unwrap().count = Some(3);
    let err = e.validate("lux", 3).unwrap_err();
    for token in ["lux.E", "launch", "basic_effects[0]", "count"] {
        assert!(err.contains(token), "{err}");
    }
}

#[test]
fn graph_validation_does_not_invent_a_collision_on_blink() {
    let mut e = shipped("ezreal", 3);
    rule(&mut e, "volley").triggers = vec![Trigger::OnDashHit];
    let err = EventIndex::compile(&e.effects).unwrap_err();
    assert!(err.contains("shift") && err.contains("OnDashHit"), "{err}");
}

#[test]
fn only_supported_dash_permissions_are_accepted() {
    let kit = super::v3_scenarios::submitted(Champion::Amumu);
    let q = &kit.spells[1];
    assert!(EventIndex::compile(&q.effects).is_ok());
    q.validate(&kit.key, 1).unwrap();
    let mut broken = q.clone();
    let BasicEffect::Dash {
        permissions: Some(p),
        ..
    } = &mut rule(&mut broken, "dash_to_target").basic_effects[0]
    else {
        panic!()
    };
    p.allow_spell_casts = true;
    let err = broken.validate(&kit.key, 1).unwrap_err();
    for token in ["amumu.Q", "dash_to_target", "permissions", "allowed_spells"] {
        assert!(err.contains(token), "{err}");
    }
    let previous: Ability = serde_json::from_str(include_str!("amumu_q.json")).unwrap();
    assert!(
        !previous.valid("amumu", 1),
        "unbound legacy dash reveal must stay rejected"
    );
}

#[test]
fn published_conditions_must_have_a_consumer_for_all_tags() {
    let mut e = shipped("ahri", 3);
    // A tag that does not arrive from this producer must not be rescued by
    // the sibling OnSpellHit, in either JSON order.
    for bad in 0..=1 {
        let r = rule(&mut e, "charm");
        r.triggers = vec![Trigger::OnSpellHit];
        r.triggers.insert(bad, Trigger::OnAreaHit);
        let err = e.validate("ahri", 3).unwrap_err();
        assert!(
            err.contains("OnAreaHit") && err.contains(&format!("triggers[{bad}]")),
            "{err}"
        );
    }
}

#[test]
fn reserve_diagnostics_locate_the_missing_input_or_operation() {
    let mut drafts: Vec<crate::catalog::Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    drafts.extend(read_catalog(PACK).unwrap().kits);
    let mut old = drafts.iter().find(|k| k.key == "veigar").unwrap().spells[4].clone();
    old.projectile_mut().unwrap().speed = None;
    let missing = old.validate("veigar", 4).unwrap_err();
    assert!(missing.contains("launch") && missing.contains("SendProjectile.speed"));
    let mut w = drafts.iter().find(|k| k.key == "veigar").unwrap().spells[2].clone();
    let BasicEffect::Vision { radius, .. } = &mut rule(&mut w, "telegraph_vision").basic_effects[0]
    else {
        panic!()
    };
    *radius = None;
    let missing = w.validate("veigar", 2).unwrap_err();
    assert!(missing.contains("telegraph_vision") && missing.contains("Vision.radius"));
    for (champ, slot, needles) in [
        ("soraka", 2, ["soraka.W", "cost.health"]),
        ("jax", 3, ["evasion", "Dodge"]),
        ("jax", 1, ["leap", "Dash.speed"]),
    ] {
        let kit = drafts.iter().find(|k| k.key == champ).unwrap();
        let err = kit.spells[slot].validate(champ, slot).unwrap_err();
        for field in needles {
            assert!(err.contains(field), "{err}");
        }
    }
}

#[test]
fn rejects_phantom_parameters_at_pack_admission_not_only_in_the_builder() {
    use sha2::{Digest, Sha256};
    let mut c = read_catalog(PACK).unwrap();
    let m = c.kits.iter_mut().find(|k| k.key == "morgana").unwrap();
    m.spells[2].area_mut().unwrap().shape = Shape::Cone;
    let body = bincode::serialize(&c).unwrap();
    let mut pack = PACK[..12].to_vec();
    pack.extend((body.len() as u32).to_le_bytes());
    pack.extend(Sha256::digest(&body));
    pack.extend(body);
    assert!(matches!(read_catalog(&pack), Err(Reject::InvalidConfig)));
}

#[test]
fn reversed_contact_tags_remain_valid_and_do_not_hide_an_unsupported_mode() {
    let mut q = shipped("ezreal", 1);
    for tags in [
        [Trigger::OnHit, Trigger::OnSpellHit],
        [Trigger::OnSpellHit, Trigger::OnHit],
    ] {
        let refund = rule(&mut q, "refund");
        refund.triggers = tags.into();
        refund.conditions = vec![Condition::Hero, Condition::HealthLost];
        assert!(q.valid("ezreal", 1));
        let mut wrong = q.clone();
        wrong.projectile_mut().unwrap().on_hit = false;
        assert!(!wrong.valid("ezreal", 1));
    }
}

#[test]
fn merged_effects_refuse_unused_fields_even_when_primary_value_is_valid() {
    for (c, slot, key, op, extra) in [
        ("ashe", 1, "stacks", 0, serde_json::json!({"consume":5})),
        (
            "garen",
            2,
            "courage",
            0,
            serde_json::json!({"reset_on_death":true}),
        ),
        (
            "garen",
            2,
            "courage",
            1,
            serde_json::json!({"scaling":{"per_stack":"courage","duration_ms_per_ap":1}}),
        ),
        (
            "ashe",
            4,
            "stun",
            0,
            serde_json::json!({"policy":{"distance":{"min_ms":1000,"ms_per_unit":1.25},"dispellable":true}}),
        ),
        (
            "lux",
            0,
            "preserve_mark",
            0,
            serde_json::json!({"enables":"unknown"}),
        ),
    ] {
        let mut d = shipped(c, slot);
        let p = &mut rule(&mut d, key).basic_effects[op];
        let mut j = serde_json::to_value(&*p).unwrap();
        j.as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap()
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        *p = serde_json::from_value(j).unwrap();
        assert!(!d.valid(c, slot), "{c} {key} {extra}");
    }
}

#[test]
fn return_reference_and_its_enabled_pulse_must_follow_the_producer_chain() {
    let mut q = super::v3_scenarios::submitted(Champion::Soraka).spells[1].clone();
    assert!(EventIndex::compile_spell(&q).is_ok());
    let mut wrong = q.clone();
    let BasicEffect::SendProjectile(p) =
        &mut rule(&mut wrong, "rejuvenation_return").basic_effects[0]
    else {
        panic!()
    };
    p.return_path.as_mut().unwrap().effect = "slow".into();
    assert!(EventIndex::compile_spell(&wrong).is_err());
    rule(&mut q, "rejuvenation").enables = Some("damage".into());
    assert!(EventIndex::compile_spell(&q).is_err());
}
#[test]
fn attack_intent_must_be_bound_to_an_arriving_unit_dash() {
    let mut q = super::v3_scenarios::submitted(Champion::Jax).spells[1].clone();
    let data = &mut rule(&mut q, "attack_order");
    data.triggers = vec![Trigger::OnRelease];
    data.from = None;
    assert!(EventIndex::compile_spell(&q).is_err());
}
