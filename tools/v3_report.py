"""Deterministic reports for the V3 capability probe. No browser dependencies."""
from pathlib import Path
import json


def diagnostics(row):
    parts = []
    if not row['reviewed']:
        parts.append('定義已變動或尚未審查')
    for code in row['gate']:
        rules = ', '.join(k for k, v in row.get('blockers', {}).items() if v == code)
        parts.append(code + (f' ({rules})' if rules else ''))
    return '、'.join(parts) or '通過'


def markdown(report):
    """On-disk snapshot. Counts refer to rules, not distinct tests or hits."""
    rows = report['entries']
    lines = [
        '# V3 執行支援矩陣',
        '',
        '由 [v3_support.py](../tools/v3_support.py) 產生。執行 `./run.ps1 support` 會重新驗證並輸出本機'
        ' [互動報告](../reports/v3-support.html) 和 [JSON](../reports/v3-support.json)。'
        '沒有產生報告時可直接閱讀下表。',
        '',
        '## 判讀',
        '',
        '- [Rust 探針](../sim-core/src/spells_test/v3_support.rs) 讀取目前的 Serde 列舉、正式規則包和原始候選包。'
        '技能逐條核對 EventIndex 及事件來源，裝備與打野夥伴另走 item_contracts。未使用的列舉只代表已宣告。',
        '- 正式驗證直接呼叫 [SpellDefinition::valid](../sim-core/src/catalog.rs)，不刪除缺值操作。'
        '通過單欄驗證仍需英雄登錄、整套配置檢查與實戰驗收。正式名錄與選角不因報告而改變。',
        '- 單局證據來自[人工對應表](../tools/v3_evidence.json)與當次通過的 Rust 測試。'
        '案例只支持所列路徑，不推論其他作用、其他參數或所有條件分支。未連結案例不代表功能一定不存在。'
        '公式、排程、結構與預期拒絕另列，不計正向單局。',
        '- 「已發行」表示正式包的規則。「證據齊」要求已發行、內容指紋一致、每條規則均有正向單局對應、'
        '各操作均有關聯且無已記錄缺口。這是回歸證據門檻，不代表與外部遊戲完全一致。',
        '',
        '| 群組 | 項目 | 規則 | 正式驗證 | 有單局正例 | 有拒絕案例 | 已發行 | 證據齊 |',
        '|---|---:|---:|---:|---:|---:|---:|---:|',
    ]
    names = {'live': '正式技能', 'reserve': '候選技能', 'item': '具效果的裝備與夥伴規則組'}
    for domain, n in report['summary'].items():
        lines.append(f"| {names[domain]} | {n['entries']} | {n['rules']} | {n['contract']} | "
                     f"{n['world_tests']} | {n['rejections']} | {n['released']} | {n['ready']} |")
    lines.extend(['', '## 待補單局證據的能力', '',
                  '按型別計算。只要有一個使用位置連結正例就列為有案例，不代表所有使用方式均已驗證。'
                  '沒有任何引用的宣告獨立列出，不算作執行缺口。',
                  '', '| 類別 | 宣告 | 有正例 | 已引用但未連結正例 | 未使用 |',
                  '|---|---:|---:|---:|---|'])
    pending = []
    for family, caps in report['matrix'].items():
        idle = [k for k, v in caps.items() if not v['uses']]
        unknown = [k for k, v in caps.items() if v['uses'] and not v['world']]
        tested = len(caps) - len(idle) - len(unknown)
        lines.append(f"| {family} | {len(caps)} | {tested} | {len(unknown)} | {', '.join(idle) or '—'} |")
        for key in unknown:
            slots = sorted({path.rsplit('.', 1)[0] for path in caps[key]['uses']})
            pending.append(f"| {family} | `{key}` | {', '.join(slots)} |")
    lines.extend(['', '| 類別 | 未連結正例 | 引用位置 |', '|---|---|---|', *pending])
    lines.extend(['', '## 候選欄位的正式驗證', '',
                  '以下檢查可同時失敗，不能直接加總。contract 一列只統計未命中其他診斷的拒絕。',
                  '', '| 診斷 | 欄位數 | 如何解讀 |', '|---|---:|---|'])
    reasons = {
        'incomplete': '原圖標記參數或時序未齊，施法入口會拒絕。先查資料缺口。',
        'plan': 'validate_plan 未通過。檢查位移、發射、強化或重施參數的支援組合。',
        'selector': 'valid_selector 未通過。檢查多事件、條件、目標查詢的組合。',
        'header': '事件選擇通過，valid_header 未通過。核對持續時間、週期與疊層。',
        'contract': '其他正式驗證未通過。逐欄列出人工核對的路由或效果綁定差異，不假定只有單一原因。',
    }
    for code, note in reasons.items():
        lines.append(f"| `{code}` | {report['summary']['reserve']['blockers'].get(code, 0)} | {note} |")
    reserve = {k: v for k, v in rows.items() if v['domain'] == 'reserve'}
    accepted = [k for k, v in reserve.items() if v['contract']]
    features = [k for k, v in reserve.items() if v['world_tests'] and not v['contract']]
    lines.extend(['', '已通過單欄正式驗證的候選項目為 ' + ('、'.join(accepted) or '零') + '。',
                  f'另有 {len(features)} 欄具備局部單局正例，但仍未通過正式驗證。'
                  '可從[正式路由與綁定](../sim-core/src/spell_contracts.rs)、'
                  '[動作驗證](../sim-core/src/actions.rs)、[事件輸入](../sim-core/src/bindings.rs)及[原圖完整性](../sim-core/src/graph.rs)追查。',
                  '', '離線報告與命令列會顯示 Rust 正式驗證的第一個拒絕原因（binding_error）。修正這一項後，仍須重驗其他條件及操作。'])
    lines.extend(['', '## 逐欄診斷', '',
                  '單局欄顯示有正例關聯的規則數／總規則數。右欄只列對應缺口或缺正例的規則。'
                  '其餘參數待核事項見[原稿備註](../content/reserve/manifest.json)。'])
    for domain in ['reserve', 'live', 'item']:
        lines.extend(['', '### ' + names[domain], '',
                      '| 項目 | 正式驗證 | 單局 | 待驗證路徑 |', '|---|---|---:|---|'])
        for key, entry in rows.items():
            if entry['domain'] != domain:
                continue
            rules = entry['rules']
            n = sum(bool(r['world_tests']) for r in rules.values())
            missing = [entry['review_note']] if entry['review_note'] else []
            for label, rule in rules.items():
                gaps = ' '.join(rule['gaps'])
                if not rule['world_tests'] or gaps:
                    missing.append(f'`{label}` {gaps}'.rstrip())
                elif uncovered := sorted({v[0] for v in rule['operations']} - set(rule['tested_ops'])):
                    missing.append(f"`{label}` ({', '.join(uncovered)})")
            lines.append(f"| {key} | {diagnostics(entry)} | {n}/{len(rules)} | {' · '.join(missing) or '—'} |")
    lines.extend(['', '## 能力索引', '',
                  '下表按不同的規則鍵計數，同一條規則內重複操作只計一次。正式、候選兩欄是'
                  '通過技能圖編譯的引用數，裝備欄為專用合約的引用數。'
                  '「單局」含隔離案例，「已發行」只含正式技能與裝備。'
                  '系統欄為 Trigger 擁有者或 BasicEffect 目的地，Condition 由各消費端判斷。'])
    for family, caps in report['matrix'].items():
        lines.extend(['', f'### {family}（{len(caps)}）', '',
                      '| 型別 | 系統 | 正式 | 候選 | 裝備 | 單局 | 已發行 | 證據齊 |',
                      '|---|---|---:|---:|---:|---:|---:|---:|'])
        for name, cap in caps.items():
            counts = cap['counts']
            system = ', '.join(cap['systems']) or ('未使用' if not cap['uses'] else '依規則')
            lines.append(f"| `{name}` | {system} | {counts['live']} | {counts['reserve']} | "
                         f"{counts['item']} | {len(cap['world'])} | {len(cap['released'])} | {len(cap['ready'])} |")
    lines.extend([
        '', '## 更新與驗證', '',
        '在引擎根目錄執行以下命令。只需本機 Rust 與 Python 環境，工具不啟動正式對局或訓練程序。',
        '',
        '```powershell',
        './run.ps1 support',
        '.\\.venv\\Scripts\\python.exe -B -X utf8 tools/v3_support.py --champion kassadin',
        '.\\.venv\\Scripts\\python.exe -B -X utf8 tools/v3_support.py --check',
        '```',
        '',
        '- `support` 會執行 sim-core 的單元測試、更新這份文件與離線報告。'
        '`--check` 會檢查快照和證據是否過期。`--strict` 可搭配 `--champion` 檢查該英雄是否已發行且證據齊全。',
        '- 新增、移動或變更技能會更改內容指紋。舊的案例對應不會沿用。先逐條核對，'
        '再更新 `tools/v3_evidence.json` 對應項目的 `signature` 與測試名稱，重新產生報告。',
        '- `world` 以完整 Rust 測試名稱對應規則鍵。若只驗證一部分操作，用 `規則鍵/操作名` 限縮。'
        '`checks` 記錄公式與結構驗證，`rejections` 記錄預期拒絕。'
        '`gaps` 與 `note` 是人工核對說明。只改指紋無法驗證測試斷言是否足夠。',
    ])
    return '\n'.join(lines) + '\n'


def export(folder, report):
    folder.mkdir(exist_ok=True, parents=True)
    data = json.dumps(report, ensure_ascii=False, separators=(',', ':'))
    template = Path(__file__).with_name('v3_support.html').read_text(encoding='utf-8')
    html = template.replace('/*AUDIT_DATA*/', data.replace('<', r'\u003c'))
    (folder / 'v3-support.json').write_text(data + '\n', encoding='utf-8', newline='\n')
    (folder / 'v3-support.html').write_text(html, encoding='utf-8', newline='\n')
