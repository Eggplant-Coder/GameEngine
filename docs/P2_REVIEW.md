# P2 驗收紀錄

**發行基準 `R002.A001.B0002`，33 ms / Tick，5v5。** 本版處理效果實例結束和獨立延遲單發。保留原本的四個效果儲存區與各自的執行時序。候選技能只在隔離的單局測試中載入，正式可選名錄仍為 10 位。

[發行紀錄](../releases/R002.A001.B0002/baseline.json) · [版本與相容性](VERSIONING_COMPATIBILITY_PROPOSAL.md) · [技能支援矩陣](V3_SUPPORT.md) · [通訊與存檔](../protocol/README.md)

## 本次變更

| 項目 | 實作結果 |
|---|---|
| G1 | [效果實例](../sim-core/src/effects.rs) 實際終止時，只有已綁定後續動作的實例交出施法上下文。清理完畢後由 [World](../sim-core/src/timelines.rs) 通知原始技能圖，沿用來源、條件、目標、事件深度和工作量檢查 |
| G2 | [ScheduledAction](../sim-core/src/scheduled.rs) 保存獨立單發的身分、建立時間、截止 Tick 和執行階段。盧登、遠古龍斬殺及已承諾的後續箭矢移入同一個 World 佇列 |
| G3 | 移除 `Continuation`、`defer_rule`、`continue_actions` 和舊箭矢延遲清單。布里茨 W 的後段沒有第二個計時器 |
| G4 | 七個原有的狀態建立入口共用 `EffectInstance::new`，插入時才分配或沿用 ID。共享層數、恐懼中心、曲線與飛行護盾仍由各入口處理 |
| G5 | [流血](../sim-core/src/darius.rs) 和 [週期傷害](../sim-core/src/periodic.rs) 共用 [Impact::periodic](../sim-core/src/combat.rs)。各自推進原時鐘，保留傷害學派、到期時間及命中視窗 |
| G6 | [還原檢查](../sim-core/src/invariants.rs) 允許已附著但未疊層的崔絲塔娜 E，驗證狀態種類、技能定義、來源、施放、雙方生命輪次與層數上限。其他印記仍拒絕零層 |

## 效果結束

```text
OnRelease
  ├─ movement_speed ──▶ 移速狀態
  └─ attack_speed   ──▶ 攻速實例，保存原施放與來源規則
                          ├─ Refresh     更新期限，保留 ID
                          └─ 終止        移除貢獻、更新快取
                              └─ OnEffectEnd (from = attack_speed)
                                  └─ EndReasonIn [Expired] ──▶ self_slow
```

- 在 T0 釋放 W，T152 處理舊效果結束，T198 緩速結束。T60 延長攻速到 T212，緩速隨之改在 T212 至 T258 生效。這裡的 Tick 是處理時點，執行完成後 World 的 Tick 已經前進一格。
- 提前解除、替換、死亡或換生命皆不補發 W 緩速。部分扣盾、區域掃描重建、延長同一實例不算終止。兩個施法者和同一規則的獨立實例各自結束。
- 賈克斯 E 沿用既有防禦狀態。重施與到期共用一次終止權，透過 `OnEffectEnd → QueryArea → OnAreaHit` 查詢當下目標。沒有額外的 `OnAreaEnd` 引爆路徑。
- 科加斯 Q 的「成功擊飛後延遲，提前解除不取消」仍屬獨立語義，本輪未啟用。沒有已核准用途的通用 `FireTrigger` 也未提前加入。

## 延遲工作

| 情境 | 驗收行為 |
|---|---|
| 盧登選人 | 0、2、5 和超過上限的 7 個候選，依原距離和序號排序。主傷害及裝備冷卻各處理一次。528 ms 在 T+16 提交，330 ms 的測試變體在 T+10 提交 |
| 同來源、同目標 | 將兩筆工作直接交給排程器，同 Tick 到期的 80 和 85 各執行一次。若第二筆晚 4 Tick 建立，則分別在 T116 和 T120 執行。正式裝備的 12 秒冷卻未調整 |
| 來源與目標 | 來源死亡或復活時保留原傷害快照，來源 generation 已失效則丟棄。走出半徑不改選。目標已死亡、換生命或換 generation 時不命中。命中時新增的護盾可吸收傷害，凝滯照常阻擋 |
| 遠古龍斬殺 | 保留原本鎖定，執行時讀取目標的生命和防護值。一般灼燒仍走週期池。同一擊同時觸發盧登和斬殺時，兩者同在 T+16 結算，保留同一父事件與各自唯一的命中事件 ID。魔防在等待時增加至 100，盧登按命中時的魔防減傷 |
| 艾希 Q | 第一支箭按原流程發射，其餘四支從原釋放時刻計算 T+3、T+5、T+7、T+9，發射當下不多推進一個飛行 Tick |

傷害工作使用原傷害事件 ID 和操作序號。斬殺用序號 0，盧登各個次要目標使用不同的正序號。箭矢身分由普攻釋放 Tick、攻擊者及箭序決定。只允許在生產該工作的 Tick 排入，所有工作都在之後的 Tick 執行。World 保存上一個已完成 Tick 的最後事件序號，防止已結算的傷害通知在讀檔後重新排程。無須保存整場所有已完成工作的清單。

## 版本與重播

| 介面 | R001 | R002 | 原因 |
|---|---|---|---|
| 規則 | R001 | R002 | 合法的獨立工作不再互相覆寫，`rules_logic_revision` 升至 2 |
| PlayerAdapter | A001 | A001 | 玩家操作及觀測契約相同 |
| 正式建置 | B0001 | B0002 | 第二次正式本機建置 |
| Snapshot | LS11 | LS12 | 保存終止來源、排程、原始傷害及防重送狀態 |
| ReplayDigest | 1 | 2 | 變更截止狀態的驗證欄位，納入效果終止與獨立工作 |
| 回放外層 | JSON V3、LRP3 | JSON V3、LRP3 | 輸入編碼與標頭可沿用 |
| 其他 | LDB15、LSB 2.1 | LDB15、LSB 2.1 | 正式資料表布局及通訊欄位未改變 |

R001 舊紀錄保留。R002 拒絕 R001 快照與兩種回放，跨規則的行為對照使用同一組指令分別執行。

## 驗證紀錄

| 檢查 | 結果 |
|---|---|
| Rust 工作區 | 635 項通過，包含 28 項 P2 專項與另外執行的兩項長局測試。格式和 Clippy 通過 |
| Python | 發行流程 63 項及技能支援矩陣 12 項通過 |
| 版本檢查 | A001 契約紀錄、LSB schema 和正式 LDB 檔案摘要與 R001 一致。R001 封存檔保持原樣 |
| 封存後重驗 | [JSON V3](../releases/R002.A001.B0002/sample.rift) 及 [LRP3](../releases/R002.A001.B0002/sample.lrp) 重播到 T1801，67 筆命中，摘要一致 |
| 技能覆蓋 | 正式技能 50/50 欄、裝備及夥伴 36/36 組通過契約。候選 60 欄中 51 欄有單局證據、4 欄通過正式契約 |

在 Engine 根目錄以 `.\run.ps1 release` 重新建置並執行發行測試。使用 `.\.venv\Scripts\python.exe -B tools/test_v3_support.py` 檢查技能證據，或以 `.\.venv\Scripts\python.exe -B tools/versioning.py` 只驗證既有建置與同 R 的封存樣本。

- [技能與實例測試](../sim-core/src/spells_test/p2_effects.rs) 和 [延遲工作測試](../sim-core/src/equipment_test/migration/p2_scheduled.rs) 先在舊行為下重現問題，再驗證修正結果。另有 [延遲參數對照](../sim-core/src/equipment_test/migration/parameters.rs)。
- R001 和 R002 各自從 seed 183 開局，在 T0 送出預定 T1 的購買與攻擊移動，在 T1801 送出預定 T1803 的停止。藍方第 0 席 T1 至 T2401 的 `render` 資料逐 Tick 比對，2,401 份皆一致。這是固定案例的回歸檢查，不代表所有對局都相同。
- [待發箭矢跨平台測試](../reference/pending-volley.cjs) 以 seed 184 經正式指令入口施放。T534 還有四支箭待發，T542、T545、T547、T549、T551 各命中一次。T559 對照原生回放、LS12 還原、WASM 和打包 Worker。
- 驗收不依賴 AI 或模型。打包 Worker 以 Node 執行，未做 Chrome 手動操作或美術比較。
