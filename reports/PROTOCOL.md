# 終驗方法

> 這份文件記錄資源搬移前的歷史驗收。完整的原始紀錄未納入 Git。獨立倉庫的目前建置與測試請見 [README](../README.md)。

使用同一候選版本進行各項驗收。每次執行完整對局前建立 declaration.json，固定核心、控制器輸入來源、種子及上限。結果保留所有場次，失敗或逾時不補抽。軟體版本與資料來源在 [version.json](../play/version.json)。

## 對局與重播

- 開發種子為 7001 至 7020。最初兩版的保留組為 91001 至 91100。修正完全同刻競爭順序後，另採事前固定的新保留組 191001 至 191100。三段不重疊。正式測試使用既有 Web-LOL 十席控制器透過轉接層下令，遊戲邏輯只在 Rust 執行。固定輸入另列為獨立回歸，不取代正常對局結果。
- 每場從 0 開始。上限 216,000 刻。不得改寫勝者、刪除建築、依比分判勝或用壓測的假人開局。勝方要有對手主堡被摧毀的 Victory 事件。每場保存被引擎接收的玩家格式命令，附入列與執行時間。
- WASM 關閉決策端後再次執行同一份命令。原生主機另讀所有回放，在一個 PID 以執行緒池分配 World。每 30 秒及終局比對完整遊戲狀態 SHA-256，包含該刻仍保留的事件、冷卻、飛彈、視野記憶與待執行指令。實體池在暫存副本依把手排序，保留影響後續編號的回收次序。
- 第 480 秒或較短對局的中點從 LSS1 另開副本。此後每一刻比對原生原局與副本的每筆命中，包括目標、吸收量、致死判定與刻度內順序。原局所有碰撞紀錄另算 SHA-256，用來判斷是否僅換了種子而實際交戰相同。另核對每個時間點的數值與池索引合法性。
- 錄製 WASM 產生的命令時使用獨立的測試工作程序，與單一原生主機多開及多執行緒重播分開計時。兩者不可混加作吞吐成績。

## 長時間多開

完全無畫面與切換觀戰各執行 1,800 秒牆鐘時間。每次使用 32 個 World、各 10 席。每一決策窗口發送 320 筆 AttackMove，讀取 NumPy 每席資源、位置、操作遮罩和實體陣列。控制流量與生命週期測試採用固定時序輸入，不執行模型。

背景使用 1.06 倍牆鐘速率保留計時餘裕。遊戲時間每秒仍為 60 刻和 8 個決策窗口。最低標準為整體每秒 1,920 刻、256 個世界決策窗口、2,560 筆席位觀測，且每場至少即時。終局後若重設，另記場次與世代。分開報告收件、實際成功、死亡等遊戲內拒絕和訊息缺口。記憶體以原生 PID 的 Windows 工作集與尖峰工作集計算，不含額外的 Python 或瀏覽器。

## 畫面和獨立前台

- 本機 Chrome 新式無頭模式，1920 × 1080、裝置比例 1、硬體加速。使用獨立暫存設定檔，額外旗標為 `--disable-direct-composition`。保留預設瀏覽器基線，未修改系統或使用者設定。
- 分開測第一次穿越野區、重走、十人團戰和集中箭雨。各場景熱身後至少 60 秒。記錄實際 requestAnimationFrame 間隔及繪製提交完成間隔。兩組都必須平均 59 FPS 以上、p99 不超過 25 ms、無超過 50 ms 的長幀。計時內不擷取畫面。無頭測量不包含實體螢幕掃描和鍵鼠硬體延遲。
- 團戰和箭雨採用固定高生命、魔力及滿等的壓測配置。保留普通傷害規則、移動、完整地圖與技能判定。箭雨使用十名艾希，尖峰至少 90 枚飛彈。兩項均排除於正式 100 場結局驗收。
- 分開測瀏覽器 WASM 與同一原生 PID 的前台 1 場加背景 20 場。前台使用專用時鐘及操作通道，背景維持批次收發。測試程式從玩家介面發出輸入，依相同 seq 的收件與生效 tick 分開查驗。真人可用相同入口操作。

## 平手規則更版

2026-12-18 複查完全同時到達的請求，在兩次重擊爭奪 300 HP 飛龍及兩個主堡同時遭致命傷的隔離測例中發現固定席位偏差。這兩個測例的輸入來自獨立測試，不取自保留組。於 13:33:51 UTC，修正前寫下 [order-protocol.json](order-protocol.json)，固定新保留組 191001 至 191100、既有控制器來源與成功條件。SHA-256 為 `382c25d8a04944ac5f0d322731624e6c774b3d47798a9159a2f0a42adda8f37c`。

新版本對照資料位於 `v1-dev` 和 `v1-100`。先用原先 20 場開發樣本的同一份指令追蹤[第一筆差異](order-delta-7001.json)，再用原有控制器依新版機制跑完驗收。改動只處理同一子刻度的資源競爭，屬於規則改版，故允許與前一版本在接觸順序、後續輸入與結局上有差異。同版本的 Win64、WASM、復原和多執行緒比較仍要求完全一致。未更改結果門檻或 AI 策略。

## 保留組出現逾時後的完整重測

平手修正版（`v1-dev`、`v1-100`）正式組有一個[逾時](v1-100/summary.json)。保留[原始指令](v1-100/191096.rift)、[建物狀態](v1-100/191096-structures.json)及[逐刻比較](v1-100/tick-trace.json)。不把這一場替換成額外新開局。新的[兵線覆核紀錄](lane-protocol.json)於 2026-12-18 15:14:12 UTC 在修改前固定，SHA-256 為 `05f838b1cd8d324ec1e926c1feab6fe11021ea47273b34925d85d9e0b6e2cd53`。

依[既有 Wiki 來源](../content/README.md)的對照修正一般兵線及建築規則，先跑獨立的失敗案例與開發組，再用相同的全部種子、初始陣容、原控制器、60 分鐘限制與主堡勝利條件重測。新版為 `v2-dev` 和 `v2-100`。這是同一份固定回歸樣本，不視為另一份未曾看過的新資料。若有逾時，該次仍為未通過。

## 修正前兩版對照

發行版加上不寫入對局狀態的逐刻事件稽核。第一次保留組與發行版共用相同的 100 個開局和控制來源。第二次量測的目的為驗證發行版和第一次結果相同。以 [compare_runs.py](../tools/compare_runs.py) 比較兩次的指令、命中時間與數值、勝者、終局刻度及戰況統計。兩版本的規則識別碼不同，各版本使用各自的完整狀態雜湊。比較兩輪時不改寫舊回放的標頭。

[verify_trace.py](../tools/verify_trace.py) 先比對原生稽核收到的錄製檔摘要，再讓 WASM 關閉決策端重跑一次。每一刻累積有序命中和分隊事件摘要。每 30 秒和結局比對原生結果。這可以驗到已離開 1,024 筆事件緩衝區的內容。空白刻度也會寫入經過的刻度編號，漏一步或覆寫事件都會失敗。輸入須完整、規則一致，不能用缺漏檔案產出通過結果。若不一致，用 [first_diff.py](../tools/first_diff.py) 查找首個不同的刻度與可見欄位。

畫面部分另將同一場 7001 的全長錄製檔用 1 倍和 4 倍牆鐘速率在瀏覽器從頭播放到終局，切換隊伍與觀測席，驗證狀態和事件。這兩個回放屬於正確性長測，可以和無畫面的輸入重播同時進行。它們的 FPS 不會併入 1080p 畫面驗收。效能組以獨立程序循序進行。

## 重跑

在專案根目錄從 PowerShell 執行。編譯和即時測試分開進行。請在同一批次完成前保持發行檔和資料不變。

```powershell
.\engine\run.ps1 release
Set-Location .\engine
$py = '..\.cuda\Scripts\python.exe'
& $py -B tools\verify_content.py
& $py -B python\example.py
& $py -B python\permissions.py
& $py -B tools\lanes.py
& $py -B tools\passive_lanes.py
& $py -B tools\mirror_attacks.py
& $py -B tools\first_diff.py --self-test
```

### 對局和交叉驗證

以下用新資料夾名稱保留上一輪結果。紀錄已存在時工具會停止。若同一版被意外中斷，可使用原命令加 `--resume`，只重用具有相同版本宣告且已完成的場次。若有需要變更玩法來排除的真實失敗，必須保留失敗樣本，另立新版本測試。

```powershell
& $py -B tools\acceptance.py dev --input reference --label rerun-dev --concurrency 3 --workers 4
& $py -B tools\compare_runs.py reports\v3-dev reports\rerun-dev
& $py -B tools\verify_trace.py reports\rerun-dev --workers 3
& $py -B tools\acceptance.py motion --input reference --label rerun-100 --concurrency 3 --workers 4
& $py -B tools\compare_runs.py reports\v3-100 reports\rerun-100
& $py -B tools\verify_trace.py reports\rerun-100 --workers 3
```

### 畫面、資料和重連

```powershell
& $py -B tools\legacy.py
& $py -B tools\check_scene.py --previews
& $py -B tools\camera_test.py
& $py -B tools\catalog_test.py
& $py -B tools\roster_ui.py
& $py -B tools\smoke.py
& $py -B tools\replay_ui.py
& $py -B tools\first_diff.py reports\player-sample.rift
& $py -B tools\seat_test.py reports\rerun-dev\7001.rift
& $py -B tools\reconnect_play.py
& $py -B tools\play_recording.py reports\rerun-dev\7001.rift --speed 1 --out reports\rerun-1x.json
& $py -B tools\play_recording.py reports\rerun-dev\7001.rift --speed 4 --out reports\rerun-4x.json
```

### 效能

完整對局的場景成本從開發樣本取材。以 7001 開始按序檢查，選擇第一場有雙方存活英雄同在資源坑周邊 1,600 單位內，且坑內距離 1,400 單位內有受傷仍存活大型資源的對局。只用場景是否存在做選取。原速與四倍速瀏覽器回放仍固定使用 7001。選取工具 `choose_phase.py` 只讀開發組，初查時間不納入效能成績。可核對[場景選擇紀錄](phase-selection.json)。

`measure.py` 依序量測，不會同時執行兩組。全套包含兩個各 30 分鐘的牆鐘長測，需要預留時間。各組在檔案內記錄測試命令、機器資訊、資料與執行檔版本、執行結果和輸出摘要。可把 `all` 換成 `throughput`、`resources`、`phases`、`headless`、`watch`、`startup`、`display` 只做一組。終驗預設報告位於 `engine/reports`，以下另指定結果目錄供對照。

```powershell
& $py -B tools\measure.py all --dev rerun-dev --dir reports\rerun-measure
```

兩個 30 分鐘測試也可獨立直接執行。原生主機、背景節流和瀏覽器切換方式維持一致。

```powershell
& $py -B python\multiplay.py headless --worlds 32 --threads 4 --rate 1.06 --seconds 1800 --out reports\rerun-headless.json
& $py -B tools\watch_bench.py --worlds 32 --threads 4 --rate 1.06 --seconds 1800 --reconnect --out reports\rerun-watch.json
```

### 核對本次交付的固定證據

`check_acceptance.py` 讀取本次發行的 `v3-dev`、`v3-100`、先前版本差異和各組固定報告，核對已發行檔案的內容摘要、測試覆蓋、版本、資料和門檻。沒有完整結果便不寫入新通過紀錄。`write_report.py` 會先做全部檢查才重新輸出驗收報告。

```powershell
& $py -B tools\check_acceptance.py
& $py -B tools\write_report.py
```

## 同刻移動與普攻回歸

原來的移動迴圈先處理的席位會先把位置寫回。後處理的英雄在同一刻內就能讀到前者移動後的座標。在無控制器的對稱平地上，每場兩人使用相同英雄、相同初始距離及相同速度移向對方。[修正前](mirror-baseline.json)十組中有七組後處理的紅方早一刻發動攻擊。這個案例不使用戰績調整數值。

修正前以 [movement-protocol.json](movement-protocol.json) 固定原有種子、控制程式、地圖、角色數值、時間限制及重測範圍。改為先求出整組普通移動的起手與追擊目標，再一起更新位置。小兵在相同出生節奏重評目標。固定十位英雄各驗證指定攻擊及攻擊移動，測試每種類型七個射程邊界，以及任一方在原射程內撤離和相向小兵。

[獨立失敗](movement-before.log) · [修正後的核心測試](movement-after.log) · [批次介面的覆核](mirror-staged.json) · [開發局首次不同](motion-delta-7001.json)

繼續用 7001 至 7020、191001 至 191100，不重新抽取對局。兵線修正的紀錄留在 v2，移動修正版的完整重測使用 v3。相同英雄站位與自身攻速一致時的鏡像結果，只證明普通攻擊起手對稱。不同英雄、不同陣容或非對稱地形下的對戰仍可能有顯著的勝負差異。

## 畫面量測的首輪和重測

首輪完整量測存於 [display-initial](display-initial/run-display.json)，其中單局的初次進野區、同局重走及集中箭雨超過長幀門檻。之後連續兩次重跑全部八個場景，使用相同核心、地圖、Chrome 合成設定、輸入路線與計時門檻。保留[重測一](display-recheck/run-display.json)和[重測二](run-display.json)，並將全部三輪列在結果報告。重測額外讀取瀏覽器回報的長工作，未開啟 V8 追蹤。

另外做了三個獨立診斷。開啟完整垃圾回收物件統計會讓測量本身造成長停頓。第二項只留輕量追蹤，第三項完全關閉追蹤。這些結果不用來替代正式 60 秒測試，也不能據此斷言第一輪發生長幀的原因。以下命令會另外產出診斷檔。

```powershell
& $py -B tools\frame_probe.py --seconds 75 --trace --gc-stats --out reports\rerun-probe-a.json
& $py -B tools\frame_probe.py --seconds 140 --trace --out reports\rerun-probe-b.json
& $py -B tools\frame_probe.py --seconds 125 --out reports\rerun-probe-c.json
```

完整錄製檔另量單次交戰與周圍一分鐘的處理成本。以第一個同時符合大型資源與雙方英雄在場條件的實際時段為中心，取前後各 30 秒，若接近對局開始或結束則把窗口平移至完整對局內。沒有更動判定或插入新指令。

## 凍結發行檔後的獨立盲測

在移動修正版完成全部原定回歸與效能檢查後，另外登記 100 個未跑過的種子。這組額外檢查不替換原來任何場次。使用與正式結果相同的原生執行檔、WASM、控制來源、數值、規則識別和 216,000 刻時限。種子由規則識別碼和序號 0 至 99 直接計算，範圍和前面各組不重疊。沒有以勝負篩選樣本。[預先宣告](blind-protocol.json)寫於 2026-12-18 19:18:41 UTC，SHA-256 為 `c69b68009bcf19605636440350675ca164214d261a3d2e2a15560e00d4adecd3`。執行後應以[對局宣告](blind-100/declaration.json)核對相同版本與完整種子清單。

使用已發行的同一對執行檔，在 `engine` 目錄可重播這項檢查。不同建置會改變執行檔識別，工具將拒絕以不同版本續跑這份凍結宣告。

```powershell
$py = '..\.cuda\Scripts\python.exe'
& $py -B tools\acceptance.py blind --input reference --label rerun-blind --concurrency 3 --workers 4
& $py -B tools\verify_trace.py reports\rerun-blind --workers 3
```
