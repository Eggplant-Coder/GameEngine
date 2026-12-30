"""V3 support audit. Build from current typed catalogs and named passing tests."""
import argparse
from collections import Counter
from functools import cache
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
REVIEWS = ROOT / 'tools/v3_evidence.json'
DOC = ROOT / 'docs/V3_SUPPORT.md'
FAMILIES = {'BasicEffect': 'operations', 'Trigger': 'triggers', 'Condition': 'conditions'}
DOMAINS = ('live', 'reserve', 'item')
SLOTS = 'PQWER'


def read(path):
    return json.loads((ROOT / path).read_bytes())


def inventory():
    """Use semantic JSON, not file layout or global table position, for review identity."""
    rows = {}
    for domain, path in [('live', 'content/abilities.json'), ('reserve', 'content/reserve/abilities.json')]:
        for kit in read(path):
            for slot, spell in zip(SLOTS, kit['spells'], strict=True):
                key = kit['key'] + '.' + slot
                if key in rows:
                    raise ValueError(f'duplicate {key}')
                rows[key] = (domain, spell)
    for item in read('content/items.json'):
        if item.get('effects'):
            rows[f"item.{item['id']}"] = ('item', item)
    rows['companion'] = ('item', {'effects': read('content/jungle.json')['companion_effects']})
    return rows


def signature(entry):
    # Include the usage domain: promoting a reserve kit must not carry its test
    # evidence over to the registered version without re-review.
    raw = json.dumps(entry, ensure_ascii=False, sort_keys=True, separators=(',', ':'))
    return hashlib.sha256(raw.encode('utf-8')).hexdigest()


def read_reviews():
    return read(REVIEWS)


@cache
def run_probe():
    # Same executable for the inventory and the scenario results. Never
    # infer coverage from previously built files or failed/ignored tests.
    env = dict(os.environ, V3_SUPPORT_PROBE='1', CARGO_TERM_COLOR='never')
    if (ROOT / '.cargo-cache').is_dir():
        env.setdefault('CARGO_HOME', str(ROOT / '.cargo-cache'))
    cmd = ['cargo', 'test', '--locked', '--offline', '-p', 'sim-core', '--lib',
           '--', '--test-threads=1', '--show-output', '--format=pretty', '--color=never']
    result = subprocess.run(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                            encoding='utf-8', errors='replace')
    if result.returncode:
        raise RuntimeError(result.stdout[-3500:] or f'cargo test returned {result.returncode}')
    return parse_run(result.stdout)


def parse_run(text):
    marker = 'V3_SUPPORT_JSON '
    probes = [line[len(marker):] for line in text.splitlines() if line.startswith(marker)]
    if len(probes) != 1:
        raise ValueError('expected exactly one V3 inventory from the Rust test binary')
    passed = set(re.findall(r'^test ([\w:]+) \.\.\. ok$', text, re.M))
    if 'spells_test::v3_support::support_inventory' not in passed:
        raise ValueError('support_inventory did not pass')
    return json.loads(probes[0]), passed


def tag(value):
    if isinstance(value, str):
        return value
    if len(value) != 1:
        raise ValueError(f'expected one tag, got {value}')
    return next(iter(value))


def capabilities(rule):
    for family, field in FAMILIES.items():
        for part in rule[field]:
            name, system = (part, None) if field == 'conditions' else part
            yield family, name, system


def require_same(key, left, right):
    if left != right:
        raise ValueError(f'{key} drift: {sorted(set(left) ^ set(right)) or "order or duplicates"}')


def check_rule(key, source, rule):
    if source.get('from') != rule['from']:
        raise ValueError(f'{key}: producer mismatch')
    for family, field in FAMILIES.items():
        raw = 'basic_effects' if family == 'BasicEffect' else field
        require_same(f'{key}.{field}', [tag(v) for v in source.get(raw, [])],
                     [n if field == 'conditions' else n[0] for n in rule[field]])


def attach(key, row, review, passed):
    """One named scenario may witness multiple explicitly listed bindings.
    A suffix /Op narrows the claim for mixed rules whose other ops are omitted.
    No test is inferred from a matching label, a compile or a rejection.
    """
    rules = row['rules']
    for rule in rules.values():
        rule.update(world_tests=[], gaps=[], tested_ops=[])
    row.update(checks=[], rejections=[], world_tests=[], review_note='')
    if not row['reviewed']:
        return
    if not row['contract']:
        row['review_note'] = review.get('note', '')
    for kind in ('checks', 'rejections', 'world'):
        for test in review.get(kind, []):
            if test not in passed:
                raise ValueError(f'{key}: {kind} test missing, failed or ignored: {test}')
            if kind != 'world':
                row[kind].append(test)
                continue
            claims = review['world'][test]
            if not claims or test.startswith('spells_test::v3_reserve::') or test in row['rejections'] or test in row['checks']:
                raise ValueError(f'{key}: invalid World evidence: {test}')
            for claim in claims:
                label, _, op = claim.partition('/')
                if label not in rules:
                    raise ValueError(f'{key}: missing rule {label}')
                rule = rules[label]
                names = {v[0] for v in rule['operations']}
                if op and op not in names:
                    raise ValueError(f'{key}.{label}: unknown operation {op}')
                rule['tested_ops'] = sorted(set(rule['tested_ops']) | ({op} if op else names))
                if test not in rule['world_tests']:
                    rule['world_tests'].append(test)
            row['world_tests'].append(test)
    for label, note in review.get('gaps', {}).items():
        if label not in rules or not note.strip():
            raise ValueError(f'{key}: invalid gap {label}')
        rules[label]['gaps'].append(note)


def gate(entry):
    """Non-exclusive diagnostics on the unchanged authored spell."""
    if entry['contract']:
        return []
    codes = []
    if entry['incomplete']:
        codes.append('incomplete')
    if not entry.get('plan', True):
        codes.append('plan')
    codes.extend(sorted(set(entry.get('blockers', {}).values())))
    return codes or ['contract']


def matrix(probe, reviews, passed):
    raw = inventory()
    notes = read('content/reserve/manifest.json')['notes']
    require_same('entries', set(probe['entries']), set(raw))
    require_same('schema', set(probe['schema']), set(FAMILIES))
    catalog = {family: {tag: dict(uses=[], world=[], released=[], systems=[], ready=[])
                        for tag in sorted(tags)} for family, tags in probe['schema'].items()}
    entries = {}
    for key, (domain, data) in raw.items():
        orig = probe['entries'][key]
        if orig['domain'] != domain or orig['registered'] != (domain != 'reserve'):
            raise ValueError(f'{key}: domain or registration mismatch')
        sig = signature((domain, data))
        reviewed = reviews.get(key, {}).get('signature') == sig
        labels = [e['key'] for e in data['effects']]
        require_same(f'{key}.rules', set(orig['rules']), set(labels))
        if len(labels) != len(set(labels)):
            raise ValueError(f'{key}: repeated rule')
        row = dict(orig, signature=sig, reviewed=reviewed, name=data.get('name', key),
                   note=notes.get(key, ''), released=bool(orig['registered'] and orig['contract']
                                                        and not orig['incomplete']),
                   rules={label: dict(orig['rules'][label]) for label in labels})
        row['gate'] = gate(row)
        entries[key] = row
        attach(key, row, reviews.get(key, {}), passed)
        for e in data['effects']:
            label = e['key']
            path = key + '.' + label
            rule = row['rules'][label]
            check_rule(path, e, rule)
            rule['ready'] = bool(row['released'] and rule['world_tests'] and not rule['gaps']
                                 and set(rule['tested_ops']) == {v[0] for v in rule['operations']})
            for family, name, system in capabilities(rule):
                if name not in catalog[family]:
                    raise ValueError(f'{path}: undeclared {family}.{name}')
                cap = catalog[family][name]
                if system and system not in cap['systems']:
                    cap['systems'].append(system)
                if path in cap['uses']:
                    continue  # count distinct rules, not repeated ModifyStat operations
                cap['uses'].append(path)
                if row['released']:
                    cap['released'].append(path)
                if rule['world_tests'] and (family != 'BasicEffect' or name in rule['tested_ops']):
                    cap['world'].append(path)
                if rule['ready']:
                    cap['ready'].append(path)
        row['ready'] = bool(row['released'] and row['rules'] and not row['rejections'] and
                            all(rule['ready'] for rule in row['rules'].values()))
    return {'schema_version': 1, 'matrix': catalog, 'entries': entries,
            'obsolete': sorted(set(reviews) - set(raw))}


def summarize(report):
    rows = list(report['entries'].values())
    summary = {}
    for domain in DOMAINS:
        subset = [x for x in rows if x['domain'] == domain]
        summary[domain] = dict(
            entries=len(subset), rules=sum(len(e['rules']) for e in subset),
            **{field: sum(bool(e[field]) for e in subset)
               for field in ('contract', 'incomplete', 'released', 'reviewed', 'world_tests',
                             'checks', 'rejections', 'ready')},
            blockers=dict(Counter(k for x in subset for k in x['gate'])),
        )
    return summary


def decorate(report):
    entries = report['entries']
    labels = {'ashe': '艾希', 'garen': '蓋倫', 'masteryi': '易大師', 'ahri': '阿璃', 'leona': '雷歐娜',
              'ezreal': '伊澤瑞爾', 'darius': '達瑞斯', 'vi': '菲艾', 'lux': '拉克絲', 'morgana': '魔甘娜',
              'nasus':'納瑟斯','amumu':'阿姆姆','kassadin':'卡薩丁','blitzcrank':'布里茨','veigar':'維迦',
              **read('content/reserve/manifest.json')['labels']}
    for key, row in entries.items():
        row['label'] = labels.get(key.split('.')[0], '')
        row['schema'] = True
        row['compiler'] = 'item_contract' if row['domain'] == 'item' else 'event_index'
        for label, rule in row['rules'].items():
            rule['runtime'] = ('shipped' if row['released'] else
                               'isolated' if rule['world_tests'] else 'unverified')
    for table in report['matrix'].values():
        for cap in table.values():
            cap['schema'] = True
            cap['counts'] = dict.fromkeys(DOMAINS, 0)
            for path in cap['uses']:
                cap['counts'][entries[path.rsplit('.', 1)[0]]['domain']] += 1
            counts = cap['counts']
            cap['spell_graph'] = bool(counts['live'] + counts['reserve'])
            cap['item_contract'] = bool(counts['item'])
            cap['runtime'] = ('shipped' if cap['released'] else
                              'isolated' if cap['world'] else 'unverified')
    report['summary'] = summarize(report)
    return report


def unresolved(report):
    return [key for key, row in report['entries'].items() if not row['reviewed']]


def describe(key, row):
    state = '正式' if row['released'] else '草案'
    return (f"{key} {state} / " + ('驗證通過' if row['contract'] else ', '.join(row['gate'])) +
            f" / {len(row['world_tests'])} 個單局案例" + ('' if row['reviewed'] else ' / 待重審'))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--write', action='store_true', help='refresh the tracked Markdown snapshot')
    mode.add_argument('--check', action='store_true', help='reject stale reviews or Markdown')
    parser.add_argument('--champion', help='print diagnostics for one champion key')
    parser.add_argument('--strict', action='store_true', help='require all selected slots to be ready')
    args = parser.parse_args()
    probe, passed = run_probe()
    result = decorate(matrix(probe, read_reviews(), passed))
    selected = result['entries']
    if args.champion:
        prefix = args.champion.lower() + '.'
        selected = {k: v for k, v in selected.items() if k.startswith(prefix) and v['domain'] != 'item'}
        if not selected:
            parser.error('unknown champion: ' + args.champion)
    from v3_report import markdown, export
    rendered = markdown(result)
    export(ROOT / 'reports', result)
    for domain, counts in result['summary'].items():
        print(f"{domain:8} {counts['entries']} entries, {counts['rules']} rules, "
              f"{counts['contract']} contracts, {counts['world_tests']} with World evidence")
    print('reports/v3-support.html  reports/v3-support.json')
    for key, row in selected.items():
        if args.champion or not row['reviewed'] or (args.strict and not row['ready']):
            print(describe(key, row))
            if row.get('binding_error'):
                print('  ', row['binding_error'])
            if route := row.get('execution'):
                print('  ', route['entry'], '->', route['target'], '->',
                      ' + '.join(route['operations']), f"({route['time']})")
                if row.get('legacy_binding_error'):
                    print('   舊契約', row['legacy_binding_error'])
            if row['review_note']:
                print('  ', row['review_note'])
            if not row['reviewed']:
                print('   signature', row['signature'])
            for name, rule in row['rules'].items():
                diagnostics = rule['gaps'][:]
                if name in row.get('blockers', {}):
                    diagnostics.append(row['blockers'][name])
                if not rule['world_tests']:
                    diagnostics.append('無正向案例')
                if diagnostics:
                    print('  ', name, ' / '.join(diagnostics))
    if args.write:
        DOC.write_text(rendered, encoding='utf-8', newline='\n')
    if args.check and (unresolved(result) or result['obsolete'] or
                       not DOC.is_file() or DOC.read_text(encoding='utf-8') != rendered):
        raise ValueError('Review tools/v3_evidence.json and regenerate docs/V3_SUPPORT.md. '
                         f"Unreviewed: {unresolved(result)}. Removed: {result['obsolete']}")
    if args.strict and any(not x['ready'] for x in selected.values()):
        raise ValueError('Selected bindings have outstanding review, release or evidence gaps.')


if __name__ == '__main__':
    try:
        main()
    except (ValueError, RuntimeError, OSError) as error:
        sys.exit(str(error))
