//! Test-only inventory of the actual serde tags and compiled bindings. No
//! source scan, production registry edits, or scenario substitutions.
use super::*;
use crate::graph::EventIndex;
use serde::de::{self, DeserializeOwned, Visitor};
use serde_json::{Value, json};
use std::collections::BTreeMap;

// Focused witnesses for shipped capabilities whose surrounding spell was
// exercised without checking the individual outcome.
#[test]
fn courage_changes_both_resists_and_stops_at_the_limit() {
    let mut w = game();
    let owner = w.actor(1);
    w.s.heroes[1].courage = 149;
    w.refresh_stats(1);
    let armor = w.s.units[owner].armor;
    let mr = w.s.units[owner].mr;
    for serial in 100..102 {
        let minion = state::Unit::blank(Kind::Melee, Team::Red, Point::ZERO, serial);
        let id = w.s.units.insert(minion);
        w.s.units[id].hp = 1.;
        w.s.units[id].max_hp = 100.;
        basic(&mut w, owner, id);
        assert_eq!(w.s.heroes[1].courage, 150);
        assert!((w.s.units[owner].armor - armor - 0.2).abs() < 1e-6);
        assert!((w.s.units[owner].mr - mr - 0.2).abs() < 1e-6);
    }
}

#[test]
fn ghostblade_grace_changes_speed_at_the_deadline() {
    let mut w = game();
    let owner = w.actor(1);
    w.s.heroes[1].items[0] = 3142;
    w.refresh_stats(1);
    w.s.heroes[1].buffs.combat_until = ms(2000) + 1;
    w.gear_timers(&mut vec![]);
    assert_eq!(w.s.units[owner].flat_speed, 0.);
    go(&mut w, 1);
    w.gear_timers(&mut vec![]);
    assert_eq!(w.s.units[owner].flat_speed, 20.);
}

#[test]
fn execution_fears_and_slows_only_nearby_enemy_minions() {
    let mut w = game();
    at_pos(&mut w, 6, 0., 0.);
    let victim = at_pos(&mut w, 0, 220., 0.);
    w.s.units[victim].hp = 1.;
    let mut add = |team, x, serial| {
        let mut u = state::Unit::blank(Kind::Melee, team, Point::new(x, 100.), serial);
        u.max_hp = 400.;
        u.hp = 400.;
        w.s.units.insert(u)
    };
    let near = add(Team::Blue, 220., 100);
    let far = add(Team::Blue, 1050., 101);
    let ally = add(Team::Red, 220., 102);
    w.rebuild_index();
    targeted(&mut w, 6, Slot::R, victim);
    go(&mut w, 24);
    assert!(!w.s.units[victim].alive());
    assert!(w.s.units[near].fear.is_some());
    assert_eq!(w.s.units[near].slow, 0.99);
    assert!(w.s.units[far].fear.is_none());
    assert!(w.s.units[ally].fear.is_none());
}

#[test]
fn vi_path_stuns_before_primary_contact() {
    let mut w = game();
    at_pos(&mut w, 7, 0., 0.);
    let primary = at_pos(&mut w, 0, 720., 0.);
    let other = at_pos(&mut w, 1, 330., 0.);
    targeted(&mut w, 7, Slot::R, primary);
    for _ in 0..30 {
        let t = w.tick();
        go(&mut w, 1);
        if w.s.units[other].stunned > t {
            assert_eq!(w.s.units[other].stunned, t + ms(750));
            assert_eq!(w.s.units[primary].stunned, 0);
            return;
        }
    }
    panic!("missing intermediate path contact");
}

#[test]
fn tether_slow_and_reveal_stop_after_exit() {
    let mut w = game();
    at_pos(&mut w, 9, 0., 0.);
    let victim = at_pos(&mut w, 0, 350., 0.);
    aim(&mut w, 9, Slot::R, 0., 0.);
    go(&mut w, 20);
    assert_eq!(w.s.units[victim].slow, 0.2);
    assert!(w.effects(Team::Red, &w.s.units[victim], None).revealed > w.tick());
    at_pos(&mut w, 0, 1050., 0.);
    go(&mut w, 4);
    assert!(w.s.units[victim].slow_until <= w.tick());
    assert_eq!(w.effects(Team::Red, &w.s.units[victim], None).revealed, 0);
}

// Ask the derived deserializer for its public tag list, including variants
// not instantiated by the current catalog. Stop before parsing any payload.
#[derive(Default)]
struct Tags(&'static [&'static str]);

impl<'de> de::Deserializer<'de> for &mut Tags {
    type Error = de::value::Error;
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        variants: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Self::Error> {
        self.0 = variants;
        Err(de::Error::custom("captured enum tags"))
    }
    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        panic!("expected an externally tagged enum")
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct
        map struct identifier ignored_any
    }
}

fn variants<T: DeserializeOwned>() -> &'static [&'static str] {
    let mut tags = Tags::default();
    let _ = T::deserialize(&mut tags);
    assert!(!tags.0.is_empty());
    tags.0
}

fn tag(v: &impl serde::Serialize) -> String {
    match serde_json::to_value(v).unwrap() {
        Value::String(name) => name,
        Value::Object(fields) if fields.len() == 1 => fields.into_iter().next().unwrap().0,
        _ => panic!("expected a single public tag"),
    }
}

fn bindings(effects: &[EffectDefinition], ir: Option<&EventIndex>) -> Value {
    let mut out = BTreeMap::new();
    for (id, e) in effects.iter().enumerate() {
        let from = ir
            .and_then(|idx| idx.rules[id].from)
            .map(|n| &effects[n as usize].key);
        if let Some(idx) = ir {
            assert_eq!(from, e.from.as_ref());
            for event in e.events() {
                assert_ne!(idx.listeners(idx.rules[id].from, &[event]) & (1 << id), 0);
            }
        }
        let operations: Vec<_> = e
            .basic_effects
            .iter()
            .map(|op| json!([tag(op), op.system()]))
            .collect();
        let triggers: Vec<_> = e.events().map(|t| json!([t, t.owner()])).collect();
        let conditions: Vec<_> = e.conditions.iter().map(tag).collect();
        let info = json!({
            "from": from, "operations": operations, "triggers": triggers,
            "conditions": conditions,
        });
        assert!(out.insert(&e.key, info).is_none());
    }
    json!(out)
}

// The old route is still useful for comparisons, but "Custom" alone does
// not describe the operations the new contract actually bound.
fn composed_entry(ir: &EventIndex) -> Option<Value> {
    use crate::composition::Plan;
    Some(match ir.plan.as_deref()? {
        Plan::Reactive(contract) => json!({"entry":format!("{contract:?}")}),
        Plan::StackingStrike(p) => json!({
            "rule":p.source,"entry":"OnRelease","target":"Owner","time":"AttackWindup","windup":"BasicAttack",
            "damage_rule":p.damage,"kill_rule":p.kill,"operations":["EmpowerAttack","OnEmpoweredHit.Damage","OnKill.UpdateCounter"]
        }),
        Plan::TimedForm { form, reduced } => json!({
            "rule":form,"entry":"OnRelease","time":"SpellDuration","target":"Owner",
            "cooldown_slot":reduced.map(|i|Slot::ALL[i as usize]),
            "operations":["CreateArea","BonusHealth","FlatArmor","FlatMagicResistance","Size","AttackRange","OnAreaPulse.Damage"]
        }),
        Plan::GroundField { vision } => json!({
            "entry":"OnRelease", "target":"Ground", "time":"Release + AreaStart",
            "vision_rule":vision, "operations":["CreateArea","Vision","OnAreaStart.Damage","OnAreaPulse.Damage","WhileInsideArea.ArmorReduction"]
        }),
        Plan::EnemyRamps(p) => json!({
            "rule": p.rule, "entry": "OnRelease", "target": "EnemyHero",
            "time": "duration_ms", "range": p.range,
            "operations": p.curves.iter().map(|c| format!("{:?}", c.attribute)).collect::<Vec<_>>()
        }),
        Plan::LevelLifeSteal(_) => json!({
            "rule": 0, "entry": "OnStats", "target": "Owner",
            "time": "ChampionLevel", "operations": ["LifeSteal"]
        }),
    })
}

#[test]
fn support_inventory() {
    let schema = json!({
        "BasicEffect": variants::<BasicEffect>(),
        "Trigger": variants::<Trigger>(),
        "Condition": variants::<Condition>(),
    });
    assert_eq!(schema["Trigger"].as_array().unwrap().len(), Trigger::COUNT);
    let catalog = read_catalog(PACK).unwrap();
    let reserve: Vec<Kit> =
        bincode::deserialize(include_bytes!(concat!(env!("OUT_DIR"), "/reserve.ldb"))).unwrap();
    crate::reserve::validate(&reserve, &catalog).unwrap();
    let mut entries = BTreeMap::new();
    for (domain, kits) in [("live", &catalog.kits), ("reserve", &reserve)] {
        for kit in kits {
            let registered = Champion::from_key(&kit.key).is_some();
            assert_eq!(registered, domain == "live");
            for (i, s) in kit.spells.iter().enumerate() {
                let name = format!("{}.{}", kit.key, ["P", "Q", "W", "E", "R"][i]);
                let ir = kit.compile_slot(i).expect("invalid spell graph");
                // Check the *original* slot, even for candidates. This does
                // not register it or bypass any kit-level or roster checks.
                let binding_error = s.validate(&kit.key, i).err();
                let contract = binding_error.is_none();
                if registered {
                    assert!(contract && !ir.incomplete, "{name}");
                }
                // Independent diagnostics: several checks can reject the same
                // binding. Do not weaken valid_spell or publish a filtered copy.
                let ranks = match i {
                    0 => 18,
                    4 => 3,
                    _ => 5,
                };
                let mut blockers: BTreeMap<&str, &str> = BTreeMap::new();
                for rule in &s.effects {
                    // Reactive bindings validate their context-specific conditions
                    // and charge-limited clocks as one complete program.
                    if contract
                        && matches!(
                            ir.plan.as_deref(),
                            Some(crate::composition::Plan::Reactive(_))
                        )
                    {
                        continue;
                    }
                    if !rule.valid_selector() {
                        blockers.insert(&rule.key, "selector");
                    } else if !rule.valid_header_with_parent(ranks, s.duration_ms) {
                        blockers.insert(&rule.key, "header");
                    }
                }
                let info = json!({
                    "domain": domain, "contract": contract, "incomplete": ir.incomplete,
                    "cooldown_start":s.cooldown_start,
                    "route": s.route(), "plan": s.validate_plan(ir.plan.as_deref()).is_ok(), "blockers": blockers,
                    "binding_error": binding_error,
                    "legacy_binding_error": s.validate_legacy(&kit.key, i).err().map(|e| format!("{name}: {e}")),
                    "execution": composed_entry(&ir),
                    "registered": registered, "rules": bindings(&s.effects, Some(&ir)),
                });
                assert!(entries.insert(name, info).is_none());
            }
        }
    }
    let companion = &catalog.jungle.companion_effects;
    assert!(crate::item_contracts::valid(&catalog.items, companion));
    for (name, effects) in catalog
        .items
        .iter()
        .filter(|item| !item.effects.is_empty())
        .map(|item| (format!("item.{}", item.id), item.effects.as_slice()))
        .chain([("companion".to_owned(), companion.as_slice())])
    {
        // Items use the specialized equipment contract, not a spell graph.
        let info = json!({"domain":"item", "contract":true, "incomplete":null,
                          "registered":true, "rules":bindings(effects, None)});
        assert!(entries.insert(name, info).is_none());
    }
    if std::env::var_os("V3_SUPPORT_PROBE").is_some() {
        println!(
            "V3_SUPPORT_JSON {}",
            json!({"schema":schema,"entries":entries})
        );
    }
}
