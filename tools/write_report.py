"""Format only verified measurements. Re-run the underlying checks first."""
import json, subprocess,sys
from statistics import median
import numpy as np
from storage import GB, HEADROOM, LIMIT
from check_acceptance import read,REPORT,ENG

def sec(tick):
    t=int(round(tick/60))
    return f'{t//60}:{t%60:02d}'
def megabytes(v):return f'{v/1e6:,.2f}'
def p(v):return ' / '.join(f'{x:.2f}'for x in v)
def latency(r):return p(r[k]for k in ('p50','p95','p99','max'))
def ms(values):return p(np.percentile(values,[50,95,99,100]))
def main():
    subprocess.run([sys.executable,'-B',str(ENG/'tools/check_acceptance.py')],check=True)
    doc=read('verified')
    r=doc['checks'];out=[]
    def line(s=''):out.append(str(s).strip())
    def table(header,rows):
        line()
        line('| '+' | '.join(header)+' |')
        line('| '+' | '.join('---'for _ in header)+' |')
        for row in rows:
            assert len(row)==len(header)
            line('| '+' | '.join(map(str,row))+' |')
        line()
    h=r['holdout'];data=r['content']
    ws=read('soak-watch');machine=r['throughput']['machine']
    manifest=json.loads((ENG/'play/version.json').read_bytes())
    native=read('display-native')
    line('# 第一版驗收結果')
    line()
    line(f"""檢查完成於 {doc['time']}。使用同一版規則 `{data['rules'][:12]}`。固定保留組 {h['completed']}/100 場與凍結後額外盲測 {r['blind']['completed']}/100 場均在遊戲一小時內拆掉主堡。單一程序跑 32 場時，完全無畫面和切換觀戰各持續至少半小時，兩組最慢一場皆為每秒牆鐘 {min(r['headless']['slowest_hz'],r['watch']['slowest_hz']):.2f} 刻（背景 1.06 倍速，遊戲固定 60 Hz）。單機 WASM 首輪有三個場景超過長幀上限。兩次完整重測各八個場景皆達標，初次長幀原因未明。""")
    line()
    line('本次驗收涵蓋離線引擎、資料、操作、重播與效能。使用專案所附控制器、固定命令及已錄製的指令。未訓練模型或更改策略。真人席由瀏覽器自動化從玩家介面操作。按鍵延遲不含實體鍵盤、滑鼠和螢幕掃描，主觀手感仍須由玩家判斷。')
    line()
    line('[遊玩方式](../README.md) · [逐項檢查](verified.json) · [驗收方法與重跑命令](PROTOCOL.md) · [測試案例和能力矩陣](EVIDENCE.md) · [版本和來源](../play/version.json) · [玩法差異](../content/README.md)')
    line()
    line('## 機器與版本')
    line()
    line(f"- {machine['os']}，{machine['cpu']}，{machine['physical']} 實體核心、{machine['logical']} 邏輯處理器，{machine['memory']/2**30:.1f} GiB RAM。原生執行 Windows x64。")
    line(f"- 瀏覽器量測採 Chrome 無頭模式，獨立暫存設定檔，WebGL 2，1920 × 1080，DPR 1。渲染器為 {native['graphics']['gpu']}。依遊戲鏡頭採俯角 56°、垂直 FOV 40°、距離 2,306，瞄準高度固定 0。")
    line(f"- 資料包 LDB4，{data['champions']} 名英雄、{data['abilities']} 筆被動與技能、{data['items']} 件裝備和材料、22 種野怪或形態，{data['sources']} 組英文 PC 召喚峽谷 Wiki 頁面修訂。Web-LOL 的 `{manifest['map']}` 是地圖素材版本。")
    line(f"- 專案邏輯檔案大小 {doc['storage_bytes']/1e9:.3f} GB，包括建置產物、快取和測試紀錄。在 {LIMIT/GB:g} GB 上限中保留 {HEADROOM/GB:g} GB 後，仍可用 {doc['available_after_reserve']/1e9:.3f} GB。")
    line()
    line('## 完整對局與回放')
    table(['樣本','按主堡結束','藍 / 紅勝','最短 / 中位 / 最長','指令數','逐刻命中數','跨平台檢查點','復原後核對刻度'],
        ([title,f"{v['completed']} / {v['completed']}",f"{v['wins']['Blue']} / {v['wins']['Red']}",
          ' / '.join(sec(v[k])for k in ('min_tick','median_tick','max_tick')),f"{v['commands']:,}",f"{v['contacts']:,}",
          f"{v['checkpoints']:,}",f"{v['restored_ticks']:,}"]for title,v in [('開發 7001–7020',r['dev']),('保留 191001–191100',h),('額外盲測',r['blind'])]))
    line(f"""保留組總共推進 {h['ticks']:,} 刻。原生審核 PID {h['pid']} 使用 {h['workers']} 條工作執行緒。每局完整存檔分支皆通過。WASM 和原生的有序摘要還比對了藍方 {h['team_events'][0]:,} 筆、紅方 {h['team_events'][1]:,} 筆事件。兩隊看見同一件事時會分別計入。100 段命中紀錄各自不同。沒有逾時、崩潰、驗證錯誤或抽換失敗樣本。勝負分布只代表這個固定陣容和控制來源。""")
    line()
    orders=r['orders']
    line('191001–191100 的開局已跨版本反覆執行，當中有一場曾因逾時而回查。最新 100/100 是這組固定回歸結果。這些數字不預測任意新種子、其他英雄組合或真人遊玩的長度。')
    line()
    blind=r['blind']
    line('### 獨立盲測')
    line()
    line(f"""鎖定完整發行版本後，依[預先固定的規則](blind-protocol.json)產生 100 個與舊樣本不重疊的種子。原生 PID {blind['pid']} 使用 {blind['workers']} 條背景工作執行緒，另核對 {blind['ticks']:,} 刻與 {sum(blind['team_events']):,} 筆分隊事件。所有重播和中途復原均與 WASM 一致。這批結果和前面用於回歸的開局分開計算。固定回歸組紅方 {h['wins']['Red']} 勝，盲測組紅方 {blind['wins']['Red']} 勝。兩隊使用不同英雄和位置，並未根據這個勝負差距調整控制器、角色或數值。[結果](blind-100/summary.json) · [執行時宣告](blind-100/declaration.json) · [原生對局明細](blind-100/native.json) · [逐刻摘要](blind-100/tick-trace.json)""")
    line()
    line('### 十席指令覆蓋')
    line()
    line(f"""下表採用固定保留組。每一局的每個席位都有收到指令。單場單席最少收到 {orders['min_inputs_per_seat_per_game']:,} 筆。[逐席紀錄](v3-100/order-coverage.json)統計引擎接收並入列的指令。冷卻、資源或目標失效仍可能導致執行時拒絕。這些數字不能當成實際施放次數或有效命中數。""")
    names=['艾希','蓋倫','易大師','阿璃','雷歐娜','伊澤瑞爾','達瑞斯','菲艾','拉克絲','魔甘娜']
    table(['席位','英雄','總指令','Q','W','E','R'],
          ([q['seat'],names[q['seat']],f"{q['admitted']:,}",*[f'{n:,}'for n in q['casts']]]for q in orders['seats']))
    line('菲艾 W 是被動。這批控制器沒有下達伊澤瑞爾 E 的命令。控制器未施放的組合另有 [各級技能測試](../sim-core/src/spells_test.rs)。每招細節與視覺仍有差距。')
    line()
    line('### 同時搶資源的修正')
    line()
    line('早期版本在兩個人工製造的完全平手案例都讓藍方 64 次全勝。修正前後的測試分別見[失敗紀錄](tiebreak-before.log)和[通過紀錄](tiebreak-after.log)。引擎先看命中子刻度，只有同時競爭生命、同一護盾或同一場勝利的效果才需要平手裁決。裁決由種子、時間及角色身分導出，不消耗暴擊或野區亂數。這是可重播的引擎選擇，官方內部機制尚未核實。')
    line()
    tie=r['timing']
    line(f"""修正前兩版的 20 場開發和 100 場保留開局逐場輸入與結果相符。修正同刻競爭後，原 20 場開發局有 {tie['changed_inputs']} 場後續指令不同，{tie['changed_winners']} 場勝方改變。[版本比較](v1-dev/order-comparison.json)列出各場差異。[種子 7001](order-delta-7001.json)在第 2,878 刻首次出現命中來源次序不同。修正前已另外[固定新樣本](order-protocol.json)，本版採 191001 至 191100 進行終驗。舊樣本沒有併入新保留組。""")
    line()
    line('[開發組](v3-dev/summary.json) · [保留組](v3-100/summary.json) · [逐場紀錄](v3-100/native.json) · [每刻事件摘要](v3-100/tick-trace.json) · [前版保留組](release-100/summary.json) · [前兩版比較](release-100/comparison.json)')
    line()
    lane=r['lane']
    previous=read('v1-100/summary')
    result=next(v for v in read('v3-100/native')['results'] if v['seed']==191096)
    original_retry=next(v for v in read('v2-100/native')['results'] if v['seed']==191096)
    line('### 兵線規則與原逾時個案')
    line()
    line(f"""平手修正版在新保留組首次取得 {previous['completed']}/100。第 191096 局在第 216,000 刻仍未結束，紅方主堡有 {lane['red_hp']:,.1f} 點生命值。檢視[建築與兵線歷程](v1-100/191096-structures.json)時，小兵最長未移動且未造成傷害的時間為 {lane['idle']['creep']:.0f} 秒，沒有找到永久卡路的證據。這一輪的[原始失敗](v1-100/summary.json)一直保留。""")
    line()
    line(f"""獨立核對固定 Wiki 修訂後，以[五項失敗測例](lane-cases-before.log)修正兵線、超級兵回血、求援及混合出裝的建築普攻。[重測規格](lane-protocol.json)固定原本 100 個開局、原控制器及一小時上限。[修正後測試](lane-cases-after.log)驗證這些規則。同一個 191096 開局在兵線修正版於 {sec(original_retry['tick'])} 結束，最終移動修正版於 {sec(result['tick'])} 結束，兩次都是主堡遭摧毀。對局會因新規則產生不同後續命令，不能把原本的逾時歸因於某一個規則差異。兩次結果分開記錄。""")
    line()
    motion=r['movement']
    line('### 射程判定的同刻偏差')
    line()
    line(f"""[兵線修正版](v2-100/summary.json)再次以相同 100 個開局跑完。再用無控制器的平地鏡像測試，兩邊選同一英雄以相同速度接近。先前十組只有 {motion['old_synchronous']} 組同時起手，另外七組後更新的一方早一刻起手。此版每批先在同一組位置判定射程，再套用移動。小兵從出生時間開始計算索敵間隔。修正後十組皆同時起手，位置差為零。這是獨立的時序測例，不能單獨解釋勝率。[修正前](mirror-baseline.json) · [修正後](mirror-attacks.json) · [相同開發輸入的首個差異](motion-delta-7001.json) · [重跑宣告](movement-protocol.json)""")
    line()
    one,four=r['replay']
    line(f"""另外在瀏覽器從選角頁載入同一場 [7001 回放](v3-dev/7001.rift)。[原速](ui-v3-1x.json) 花 {one['wall_s']:.1f} 秒，[四倍速](ui-v3-4x.json) 花 {four['wall_s']:.1f} 秒。切換觀察席，兩次都到相同終局且雜湊一致。[短回放](player-sample.rift) 由玩家席的暫停選單匯出，已在瀏覽器重新載入，也經由原生主機驗證。""")
    line()
    passive=read('passive-lanes')
    line('### 不下玩家指令的對照')
    line()
    line("""[四對十人對局](passive-lanes.json)在普通峽谷執行十分鐘。每對使用相同種子並對調兩隊英雄，八場都沒有發送玩家指令。每 30 秒取樣的各路小兵數與外塔血量在各對內一致。這個對照只排除閒置英雄換隊造成的差異，不能證明地圖或正式對局的勝率平衡。""")
    line()
    line(f"""每隊保留最近 1,024 筆事件。上述測試的主要讀者每兩秒讀取一次，缺口為 {passive['regular_gaps']}。另外讓同一場的兩條隊伍事件流每 30 秒才由第二個讀者讀取，累計偵測出 {passive['delayed_gaps']:,} 筆已超出保留範圍。長期保存請使用快照與指令重播。以下長測使用每遊戲秒 8 次的外部資料交換。""")
    line()
    line('## 32 場持續多開')
    line()
    line('單一 sim-host，每個 World 十席。使用 4 條背景工作執行緒、1 份唯讀資料和 1 份基礎地圖。每秒遊戲時間固定 60 刻、8 個外部決策窗口。牆鐘倍率為 1.06，預留排程餘裕。每批送 320 筆攻擊移動，再讀十席 NumPy 觀測、可見實體和事件。未加入推論或訓練負載。')
    table(['配置','PID','牆鐘秒','最慢場 Hz','合計刻 / 秒','決策窗口 / 秒','席位觀測 / 秒','輸出 MB/s','尖峰 MB','事件缺口'],
        ([title,x['pid'],f"{x['wall_s']:.2f}",f"{x['slowest_hz']:.3f}",f"{x['hz']:.2f}",f"{x['decisions_s']:.2f}",
          f"{x['observations_s']:.2f}",f"{x['MB_s']:.2f}",megabytes(x['rss_peak']),x['lost']]
        for title,x in [('[無畫面](soak-headless.json)',r['headless']),('[觀戰](soak-watch.json)',r['watch'])]))
    line('每場至少 60 刻、8 個決策窗口、80 份觀測。32 場的合計門檻為 1,920、256、2,560。工作集只計引擎 PID，另行啟動的 Python 和瀏覽器未計入。')
    table(['配置','實際執行','遊戲內拒絕','每批 p50 / p95 / p99 / 最大 ms','超過 125 ms 批數','建立時每局增量 KiB'],
         ([name,f"{x['committed']:,}",f"{x['rejected_in_game']:,}",latency(x['batch_ms']),x['deadlines_over_125_ms'],f"{x['world_incremental_bytes']/1024:.1f}"]for name,x in [('無畫面',r['headless']),('觀戰',r['watch'])]))
    line(f"""死亡或狀態限制導致的遊戲內拒絕仍會有事件，與通訊丟失分開計算。觀戰介面切換 {ws['ui']['switches']} 次，涵蓋全部 32 場，顯示佇列合併 {ws['coalesced']} 次，漏讀 {ws['watch_lost']} 筆。中途重新載入頁面，原 PID 持續執行，讀到的刻度從 {ws['ui']['reconnect']['before'][0]:,} 增至 {ws['ui']['reconnect']['after'][0]:,}。""")

    line()
    line('## 玩家席和畫面')
    line()
    line('以下八次量測採用無頭 Chrome 的硬體加速與測試專用合成設定，與目前 CMD 啟動的可見視窗有別。每個場景熱身後記錄至少 60 秒。FPS 和 p99 依序列出瀏覽器動畫回呼、繪製完成提交的結果。兩者皆須平均至少 59 FPS、p99 不超過 25 ms、無超過 50 ms 的長幀。沒有在計時中截圖。')
    labels={'first':'初次進野區','repeat':'同局回城重走','Teamfight':'十人團戰','Barrage':'集中箭雨'}
    table_rows=[]
    inputs=[]
    regions=[]
    for key,text in [('wasm','WASM'),('native','前台 + 20')]:
        for q in read('display-'+key)['scenes']:
            a,b=q['frame'],q['complete']
            group=text+' '+labels[q['scene']]
            host=q.get('host',{})
            table_rows.append([group,host.get('pid','—'),f"{a['seconds']:.2f}",
                p([a['fps'],b['fps']]),p([a['p99_ms'],b['p99_ms']]),f"{max(a['max_ms'],b['max_ms']):.2f}",
                a['over50']+b['over50'],f"{q['tick_rate']:.3f}",
                f"{q['background']['slowest_hz']:.2f}"if host else '—',q['max_projectiles']])
            if 'jungle'in q:
                jungle=q['jungle']
                regions.append([group,f"{jungle['first_entry_s']:.2f}",f"{jungle['min_distance']:.1f}",f"{jungle['travelled']:.0f}",
                    p([jungle['frame']['p99_ms'],jungle['complete']['p99_ms']])])
                seq=q['acknowledged']
                inputs.append([group,len(seq),sum(v['event'][0]==v['submitted']for v in seq),ms([v['roundtrip_ms']for v in seq]),
                            ms([v['event_visible_to_client_ms']for v in seq])])
    table(['場景','引擎 PID','秒','FPS','p99 ms','最長 ms','超過 50 ms','前台 Hz','背景最低 Hz','飛彈峰值'],table_rows)
    line('前台 Hz 依第一幀與最後一幀可見的完整刻度差計算，端點受整刻取樣影響。核心每個遊戲秒固定 60 刻。原生前台在同一個程序中擁有獨立時鐘，背景 20 場共用批次工作池。初次進野區和重走保留同一局、場景、地圖和瀏覽器。團戰和箭雨的滿等、高生命與固定施放順序只在壓力場景啟用。')
    line()
    line('[單局原始數據](display-wasm.json) · [前台與 20 場背景](display-native.json) · [團戰畫面](native-Teamfight.png) · [箭雨畫面](native-Barrage.png) · [前台暫停重連](reconnect-play.json)')
    line()
    cam=read('camera')
    line(f"""[攝影機投影測試](camera.json)在 {len(cam['marks'])} 個不同高度的路徑點、營地與出生點還原地面座標。最大誤差 {cam['summary']['click_error']:.4f} 地圖單位。小地圖為正方形，右鍵點中心對應地圖中心。""")
    line()
    line('### 首輪長幀與兩次重測')
    line()
    line('首輪未通過完整畫面門檻。單局初次進野區、重走和箭雨的繪製提交最大間隔分別為 122.1、155.7 和 73.9 ms。首輪原生前台加 20 場全部通過。以下兩次重測沿用相同版本、設定、輸入、每場時間與門檻，額外保留瀏覽器長工作事件和畫面狀態到達時間。表中的通過場景為 4 個場景中的實際通過數。')
    previous=r['display_history']
    hist=[]
    for label,key in [('首輪','display-initial'),('重測一','display-recheck')]:
        for mode in ['wasm','native']:
            m=previous[key]['display-'+mode]
            hist.append([f'[{label} {mode}]({key}/display-{mode}.json)',4-len(m['failed']),f"{m['min_fps']:.2f}",f"{m['max_p99']:.2f}",f"{m['max_ms']:.2f}"])
    for mode in ['wasm','native']:
        rows=read('display-'+mode)['scenes']
        timings=[v[k] for v in rows for k in ('frame','complete')]
        hist.append([f'[重測二 {mode}](display-{mode}.json)',sum(q['qualified']for q in rows),
            f"{min(m['fps']for m in timings):.2f}",f"{max(m['p99_ms']for m in timings):.2f}",f"{max(m['max_ms']for m in timings):.2f}"])
    table(['輪次與後端','通過場景','最低平均 FPS','最高 p99 ms','最長間隔 ms'],hist)
    line('首輪偶發停頓仍未能歸因。另行診斷時，[大量回收統計](frame-probe-a.json)會使垃圾回收中的統計工作本身佔用數十至上百毫秒。[輕量追蹤](frame-probe-b.json)的 140 秒仍有一次超過 50 ms 的提交間隔，當時沒有相符的長時間 JavaScript 工作或長 GC。[不開追蹤](frame-probe-c.json)的 125 秒最長提交間隔 31 ms。這三組不計入畫面通過數。兩次完整重測都達標，仍不能排除其他時段發生偶發長幀。')
    line()
    line('### 首次載入和野區')
    table(['三次中位數','從啟動瀏覽器至選角 ms','從開啟頁面至選角 ms','點選進場至首份狀態 ms','空白頁 FPS','出生點 FPS'],
          ([name,f"{s['launch_ms']:.0f}",f"{s['lobby_ms']:.0f}",f"{s['first_tick_ms']:.1f}",f"{s['idle']:.2f}",f"{s['spawn']:.2f}"]
           for name,s in [('預設合成',r['startup']['default']),('無頭測試設定',r['startup']['launcher'])]))
    line('每輪[啟動測量](startup.json)建立全新 Chromium 程序及暫存設定檔，保留作業系統檔案快取。空白頁和出生點用於比較合成設定。只有無頭測試使用 `--disable-direct-composition`。目前 CMD 的可見遊戲視窗使用 Chrome 預設合成。沒有修改系統設定。地形紋理和模型會在選角前預熱。')
    private=r['startup']['launcher']['private_bytes']
    line()
    line(f'進場後取樣的 Chrome 子程序合計私用記憶體（private bytes）約 {private/1e9:.2f} GB，取三次中位數。這個數字包含單局畫面、素材、瀏覽器和 WASM 程序，不代表 GPU 專用記憶體或原生 World 增量。')
    table(['路線','進入藍 Buff 區域秒數','離中心最近距離','總移動量','進入前後 3 秒 p99 ms'],regions)
    line('野區通過點取藍方藍 Buff 中心約 (−3,603, −476) 的 900 單位內。開場加速與回城後加速不同，故抵達時間可以不同。')
    line()
    line('### 命令入列和效果生效')
    table(['場景','移動指令','在首個可用刻度生效','送出至收件回覆 ms','送出至事件回到畫面端 ms'],inputs)
    s=read('smoke')
    line(f"""時間欄依序為 p50 / p95 / p99 / 最大值。每條路線包含實際右鍵及玩家命令入口的固定移動。依序號配對收件與 Applied 事件。遊戲內的前搖另計，例如[技能操作測試](smoke.json)中艾希 W 於第 {s['cast_tick']} 刻生效，第 {s['release_tick']} 刻出箭，差 {s['windup_ticks']} 刻即 250 ms。""")
    line()
    line('## 解除牆鐘節流的吞吐')
    line()
    line('每組三次，在第 65 秒開始量 30 個遊戲秒，採十席固定指令，含 NumPy 實際讀取。下表列三次中位數，批次 p99 和尖峰工作集取三次中的最大值。這是特定時段的加速能力，長期即時驗收採上面的半小時測試。')
    all_rows=read('throughput')
    def detail(n):
        sel=[v for v in all_rows if v['worlds']==n]
        def mid(k):return median(v[k]for v in sel)
        def m(k):return f'{mid(k):,.1f}'
        return [n,m('ticks_s'),m('decisions_s'),m('observations_s'),m('receive_MB_s'),f"{mid('slowest_realtime'):.2f}×",
             p([median(x['batch_ms'][k]for x in sel)for k in ['p50','p95']]+[max(x['batch_ms'][k]for x in sel)for k in ['p99','max']]),
             megabytes(max(x['peak_rss']for x in sel)),f"{mid('rss_per_world')/1024:.1f}"]
    table(['對局數','刻 / 秒','決策 / 秒','席位觀測 / 秒','讀取 MB/s','每局倍率','批次 p50 / p95 / p99 / 最大 ms','尖峰 MB','建局增量 KiB'],
          [detail(n)for n in [1,8,16,20,32,64]])
    line('[吞吐](throughput.json) · [執行緒對照](scaling.json) · [中期](late.json) · [高密度團戰](teamfight.json) · [大量飛彈](barrage.json)')
    line()
    table(['負載','世界數','工作執行緒','總刻 / 秒中位數','三輪最慢場 Hz','最大批次 p99 ms'],
          ([title,n,w,f"{z['median_ticks']:,.1f}",f"{z['slowest']:.2f}",f"{z['worst_p99_ms']:.2f}"]
           for name,title in [('scaling','兵線'),('late','15 分鐘'),('teamfight','十人團戰'),('barrage','集中箭雨')]
           for k,z in r['throughput'][name].items() for n,w in ([(20,k)]if name=='scaling'else[(k,4)])))
    line('十人團戰與箭雨內建固定命令，外部以 Hold 讀回十席狀態。它們只代表對應的密集負荷。')
    line()
    line('### 同場完整錄製指令')
    line()
    phase=read('phase-selection')['accepted']
    line(f'按開發種子順序檢查，取[第一場發生大型資源爭奪的對局](phase-selection.json) {phase}。同一份指令分別在 Python 二進位主機和 Node 的 WASM JSON 信箱重播三次，每次都核對原始校驗。讀取時間點是 8 Hz 邊界及其間實際發令刻度。兩條路徑都讀取兩隊與十個席位，統計含命令交界、編解碼和資料讀取，排除核對和分類耗時。這一組只能比較整條呼叫路徑。')
    table(['階段','對照刻度數','原生與 Python 刻 / 秒','WASM 與 JSON 刻 / 秒'],
        ([tag,f"{s['ticks']:,}",f"{s['native']:,.1f}",f"{s['wasm']:,.1f}"]for name,tag in
          [('opening','前 3 分鐘'),('middle','15 至 20 分鐘'),('contested','雙方和受傷大型野怪同時在坑區'),('encounter','首次相遇前後約一分鐘'),('finish','結局前 1 分鐘'),('whole','全場')]
          for s in [r['phases'][name]]))
    seconds=r['phases']['contested']['ticks']/60
    line(f'雙方與受傷資源同時在場的有效時間合計約 {seconds:.2f} 秒。短樣本容易受單批排程影響，另列首次出現這項條件前後約 60 秒的實戰負荷。')
    line()
    line('大型資源條件取巴龍或飛龍坑 1,600 單位內雙方各至少一位存活英雄，且坑內出現受傷仍存活的大型資源。這些時段不一定連續。[原生](phases.json) · [WASM](phases-wasm.json)')

    line()
    line('## 容量、索引及釋放')
    line()
    life=r['resources'];u=h['usage']
    line(f"""[生命週期測試](lifecycle-final.json) 在 1、2、4、8 條工作執行緒下各推進 20 場。更換批次順序、暫停和替換其中一局後，每局都與單獨執行相同。另做 {life['resets']:,} 輪建立、還原、重設和共 {life['releases']:,} 次釋放。第一個記憶體取樣 {megabytes(life['first']['rss'])} MB，最後 {megabytes(life['last']['rss'])} MB，期間最高取樣 {megabytes(life['peak'])} MB。這是有限長度的工作集檢查，無法據此證明所有程式路徑永遠沒有洩漏。""")
    line()
    life_samples=read('lifecycle-final')['lifecycle']['samples']
    line()
    line(f"後半段的每十輪取樣工作集介於 {megabytes(min(item['rss'] for item in life_samples[len(life_samples)//2:]))} 和 {megabytes(max(item['rss'] for item in life_samples[len(life_samples)//2:]))} MB 之間。")
    line()
    line('以下是保留組 100 場的各欄最高值。每個數字獨立取最大值，可能來自不同場次和刻度。英雄與兵種等按存活數，單位槽也包含等待復活和仍在索引的記錄。')
    tags=['英雄','小兵','野怪','召喚物','守衛','建物','單位槽','飛彈','區域','標記','部分狀態效果','待處理命令','隊內事件','同刻命中','技能飛行記錄','延後發射']
    peaks=u['peaks']
    table(['類別','最高','類別','最高','類別','最高','類別','最高'],
      ([item for j in range(i,i+4) for item in (tags[j],peaks[j])]for i in range(0,16,4)))
    table(['池','容量最高值','初配或擴容紀錄數最高值'],
        ([v,u['capacity'][i],u['allocations'][i]]for i,v in enumerate(ws['pools'])))
    line(f"""空間碰撞索引在單場最高 {u['queries']:,} 次範圍查詢、{u['candidates']:,} 個已去重候選，單次最高 {u['max_candidates']:,} 個。池計數記錄容量高水位的變化，包含初配。它不代表底層配置器每次呼叫。除命令入列外主要採刻末取樣，可能合併單刻多次擴容。測試另在地圖和資源坑驗證 656 筆單位、513 枚飛彈和 128 個區域的擴容與復原。""")
    line()
    if peaks[3]==0:
        line('本次 100 場的刻末取樣未記錄到獨立召喚物。歸屬、死亡、生成和回收另由[預示者與虛空蟲測例](../sim-core/src/jungle_tests.rs)、[64 個召喚物高密度測例](../sim-core/src/stress.rs)覆蓋。')
        line()
    line('### 資料包')
    tab=read('catalog-bench')
    def catalog(kind,name):
        a=tab[kind]
        return [name,f"{a[0][0]:,}",f"{a[0][4]/1e6:.3f}"]+[f"{median(x[k]for x in a)/1e6:.3f}" for k in [1,2,3,4]]
    table(['格式','bytes','首輪總計 ms','開檔中位 ms','驗證和解碼 ms','建索引 ms','總計中位 ms'],[catalog('json','7 份 JSON'),catalog('ldb','LDB4')])
    line('在同一台機器交替讀取 [101 輪](catalog-bench.json)。首輪是程序第一次請求，保留系統磁碟快取。兩套資料都做欄位驗證並建立英雄與道具索引。LDB4 另含 SHA-256 核對。發布版直接內嵌這份表，程序啟動後共享一份規則。')
    line()
    line('## 範圍與未核實項目')
    line()
    line(f"- [自動化測試](v3-build.log)共 {data['tests']} 項 Rust 測例，含兩個額外長測。[十人操作](roster.json)有 {data['browser_actions']} 筆鍵鼠命令。[觀測遮罩](permissions.json)覆蓋 1,024 種席位組合。可信任的本機主機擁有管理權，對外提供資料時仍要由協調程式選擇席位。")
    line('- 角色資料有 25 條 A 級、25 條 B 級。這是依已有測例與已知差異所做的專案內部分級。尚有元素地形、植物、部分首領能力、符文、裝備特效、仇恨與碰撞細節等差異。')
    line('- 使用原資料夾的角色與地圖。伊澤瑞爾、達瑞斯、菲艾和魔甘娜是來源提供的簡化模型與圖示。鏡頭、動畫、命中提示和音效不代表正式客戶端。')
    line('- 結果限本機與上述版本。實際同時訓練、螢幕擷取、遠端服務和其他 GPU 負載沒有列入本次驗收。舊版與權重獨立保留，[舊入口](legacy.json)可正常載入地圖。')
    file=REPORT/'ACCEPTANCE.md'
    file.write_text(('\n'.join(out)+'\n').replace('\n\n\n','\n\n'),encoding='utf8')
    print(file)
if __name__=='__main__':main()
