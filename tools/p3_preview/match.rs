//! External consumer of either an isolated candidate pack or the published rules.
use sim_core::*;

fn send(rec: &mut Recorded, seat: u8, kind: CommandKind) {
    let w = rec.world();
    let cmd = Command {
        seat,
        kind,
        route: w.route(),
        tick: w.tick() + 1,
        seq: w.last_sequence(seat).unwrap() + 1,
    };
    rec.issue(w.seat(seat).unwrap(), cmd).unwrap();
}

#[test]
#[ignore = "invoked by tools/p3_preview/run.py or tools/p3_preview/registered.py"]
fn full_match() {
    // A direct cargo test --ignored runs a read-only mixed match. The
    // Python runners additionally request an exported recording.
    let requested = std::env::var("PREVIEW_KEYS").ok();
    let keys = requested
        .as_deref()
        .unwrap_or("nasus,amumu,kassadin,blitzcrank,veigar");
    let seat: u8 = std::env::var("PREVIEW_SEAT")
        .map(|s| s.parse().unwrap())
        .unwrap_or(1);
    let folder =
        std::path::PathBuf::from(std::env::var_os("MATCH_OUTPUT").unwrap_or_else(|| "..".into()));
    let source = if requested.is_some() {
        "expected.json"
    } else {
        "content/abilities.json"
    };
    let kits: Vec<Kit> =
        serde_json::from_slice(&std::fs::read(folder.join(source)).unwrap()).unwrap();
    let rules = shared_rules();
    assert_eq!(SEATS, 10);
    let mut cfg = Config::rift(9921);
    for (i, key) in keys.split(',').enumerate() {
        let id = Champion::from_key(key).expect("missing playable identity");
        assert_eq!(Champion::from_id(id as u8), Some(id));
        let original = kits.iter().find(|k| k.key == key).unwrap();
        assert_eq!(
            bincode::serialize(original).unwrap(),
            bincode::serialize(&rules.kits[id as usize]).unwrap()
        );
        cfg.roster[(usize::from(seat) + 5 * (i % 2) + i / 2) % SEATS] = id;
    }
    let mut rec = Recorded::new(Route::new(1, 1), cfg).unwrap();
    send(&mut rec, seat, CommandKind::Buy(1036));
    // Include the ground warning in both solo and mixed recordings, even
    // when the caster isn't the first listed seat. Q may need a live target.
    let mut casts = Vec::new();
    for (index, &champ) in cfg.roster.iter().enumerate() {
        let actor = index as u8;
        let slot = if champ.key() == "veigar" {
            Slot::W
        } else if actor != seat {
            continue;
        } else if rules.spell(champ, Slot::Q).unwrap().target_filter.is_some() {
            Slot::W
        } else {
            Slot::Q
        };
        send(&mut rec, actor, CommandKind::Learn(slot));
        casts.push((actor, slot));
    }
    rec.step_ticks(4).unwrap();
    assert!(rec.world().observe(seat).unwrap().me.items.contains(&1036));
    let mut mana = Vec::new();
    for (actor, slot) in casts {
        let me = rec.world().observe(actor).unwrap().me;
        assert_eq!(me.rank[slot.index()], 1);
        mana.push((actor, me.mana));
        let point = if cfg.roster[actor as usize].key() == "veigar" {
            me.pos.towards(Point::ZERO, 500.)
        } else {
            me.pos + Point::new(100., 0.)
        };
        send(
            &mut rec,
            actor,
            CommandKind::Cast {
                slot,
                point,
                target: None,
            },
        );
    }
    rec.step_ticks(3).unwrap();
    for (actor, before) in mana {
        assert!(rec.world().observe(actor).unwrap().me.mana < before);
    }
    let mut restored = World::restore(Route::new(21, 3), &rec.world().snapshot().unwrap()).unwrap();
    for _ in 0..90 {
        restored.step_ticks(1).unwrap();
        rec.step_ticks(1).unwrap();
        assert_eq!(rec.world().hash(), restored.hash());
    }
    let checkpoint = rec.tape();
    checkpoint.play(Route::new(2, 1)).unwrap();
    for i in 0..3 {
        let mut bad = checkpoint.clone();
        match i {
            0 => bad.rules_fingerprint[0] ^= 1,
            1 => bad.hash[0] ^= 1,
            _ => {
                bad.orders.remove(0);
            }
        }
        assert!(bad.play(Route::new(2, 1)).is_err());
    }
    let mut checkpoints = Vec::new();
    while !rec.world().done() {
        for seat in 0..10 {
            let p = if seat < 5 {
                rift()
                    .geo
                    .forts
                    .iter()
                    .find(|f| f.team == Team::Red && f.role == "nexus")
                    .unwrap()
                    .pos
            } else {
                rift().geo.paths[[2, 0, 0, 1, 2][seat as usize - 5]][7]
            };
            send(&mut rec, seat, CommandKind::AttackMove(p));
        }
        rec.step_ticks(sec(15)).unwrap();
        checkpoints.push((rec.world().tick(), rec.world().replay_digest().unwrap()));
    }
    let w = rec.world();
    assert!(w.winner().is_some() && !w.truncated());
    assert!(w.summary().towers_fallen.iter().any(|n| *n >= 5));
    let tape = rec.tape();
    let again = tape.play(Route::new(9, 3)).unwrap();
    assert_eq!(w.hash(), again.hash());
    assert_eq!(w.winner(), again.winner());
    println!(
        "winner={:?} tick={} inputs={}",
        w.winner(),
        w.tick(),
        tape.orders.len()
    );
    if requested.is_some() {
        std::fs::write(
            folder.join("preview.json"),
            serde_json::to_vec(&(tape, w.winner(), checkpoints)).unwrap(),
        )
        .unwrap();
    }
}
