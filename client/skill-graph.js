'use strict';

// The compiler owns edges. Join them to the exact revision of the published
// actions for display. Reordering the source must never attach another graph.
globalThis.skillDiagram = (() => {
  const graphs = globalThis.RiftSkillGraphs;
  const staged = graphs?.reserve?.graphs;
  const index = new Map([...(graphs?.spells ?? []), ...(staged?.spells ?? [])].map(s => [s.champion + '.' + s.slot, s]));
  const esc = v => String(v).replace(/[&<>"']/g, c => ({
    '&':'&amp;', '<':'&lt;', '>':'&gt;', '"':'&quot;', "'":'&#39;'
  })[c]);
  const show = v => esc(typeof v === 'object' ? JSON.stringify(v) : v);
  const pill = (name, cls = '') => `<span class="sg-pill ${cls}">${esc(name)}</span>`;
  const arrow = '<span aria-hidden="true" class="sg-arrow">→</span>';
  const systems = {
    DamageSystem: '計算減免、護盾吸收與實扣生命，再處理命中及擊殺反應。',
    EffectSystem: '更新對應目標的狀態、層數與到期時間。',
    SpellSystem: '處理施法、技能與被動冷卻，以及重施窗口與次數。',
    ItemSystem: '處理裝備使用、物品冷卻與能量回復。',
    ProjectileSystem: '推進投射物，沿路徑判定有效接觸與終止。',
    MovementSystem: '處理位移、合法落點與抵達條件。',
    AreaSystem: '依區域生命週期查詢範圍內的目標。',
    VisionSystem: '更新可見區域與期限。'
  };
  return (champion, slot, spell, preview = false) => {
    const key = champion + '.' + slot, data = index.get(key);
    if (!data || graphs.schema_version !== 3 || graphs.rules_hash !== RiftContent.rules_hash ||
        (preview && staged?.schema_version !== 3) ||
        data.rules.length !== spell.effects.length ||
        data.rules.some(n => n.key !== spell.effects[n.id]?.key)) {
      return '<p role="alert">技能圖與本機技能規則不符，請重新建置。</p>';
    }
    const name = id => data.rules[id]?.key;
    const children = id => data.rules.filter(r => r.from === id);
    const draw = node => {
      const def = spell.effects[node.id], next = children(node.id);
      const root = node.from == null;
      const events = node.triggers.map(t => pill(t,'sg-event')).join('<span class="sg-or">或</span>');
      const target = node.target_ref != null ? '↗ ' + name(node.target_ref) : def.target;
      const ops = node.operations.map(op =>
        `<span class="sg-route">${pill(op.kind,'sg-op')}${arrow}${pill(op.system,'sg-system')}</span>`
      ).join('');
      const owner = node.triggers.map((t, i) => `${esc(node.listeners[i])} · ${esc(t)}`).join(' / ');
      const refs = [
        node.from != null && '事件來源 ' + name(node.from),
        node.target_ref != null && '操作實例 ' + name(node.target_ref),
        node.base_hit != null && '公式引用 ' + name(node.base_hit)
      ].filter(Boolean);
      const details = node.operations.map((op,i) => {
        const parameters = def.basic_effects[i][op.kind];
        const routes = [...new Set(node.listeners.map(l => l === op.system ? '本地操作' : '跨系統操作'))].join(' / ');
        const clock = op.kind === 'CreateArea' && parameters.interval_ms
          ? '首跳 '+(parameters.first_pulse_ms ?? parameters.interval_ms)+' ms，間隔 '+parameters.interval_ms+' ms'
            +(parameters.max_pulses ? '，最多 '+parameters.max_pulses+' 跳' : '')
          : '';
        const read = op.kind === 'Damage' ? '讀取攻防快照與護盾餘額' :
            op.kind === 'ModifyStat' ? '更新狀態後由 StatSystem 取值' :
            op.kind === 'EndArea' ? '只結束指定實例，成功後觸發 OnAreaEnd' :
            op.kind === 'NativeAction' ? '專用 Rust 處理器 · ' + parameters.handler :
            clock || systems[op.system] || '';
        return `<div class="sg-detail"><b>${esc(routes)}</b> ${esc(op.kind)} ${arrow} ${esc(op.system)}
          <span>${esc(read)}</span><code>${show(parameters)}</code></div>`;
      }).join('');
      const notes = [
        ...refs.map(esc),
        ...(def.conditions ?? []).map(c => '條件 ' + show(c)),
        (def.inherit_duration ? spell.duration_ms : def.duration_ms) &&
          '持續 ' + (def.inherit_duration ? spell.duration_ms : def.duration_ms) + ' ms' +
          (def.inherit_duration ? '（共用技能期限）' : ''),
        ...['adjustment','target_cap','threshold','apply_max_to','enables','area_query']
          .filter(k => def[k] != null).map(k => k + ' ' + show(def[k])),
        def.interval_ms && '間隔 ' + def.interval_ms + ' ms',
        next.length && '後續 ' + next.map(n => esc(n.key)).join('、')
      ].filter(Boolean).join('　·　');
      return `<li><details data-rule-id="${node.id}">
        <summary><span class="sg-entry">${events}<small>${root?'':esc(name(node.from))+' → '}${esc(node.key)}</small></span>
          <span class="sg-ops">${ops}</span><span class="sg-to${node.target_ref != null?' sg-ref':''}">${esc(target)}</span></summary>
        <div class="sg-info"><div>本地監聽　${owner}</div>${notes?'<div>'+notes+'</div>':''}${details}</div>
        </details>${next.length?'<ol>'+next.map(draw).join('')+'</ol>':''}</li>`;
    };
    // Spell-level policies have no operation of their own. Keep them visible
    // without creating a fictitious node or modifying the compiled rule IDs.
    const policies = ['channel','charge','toggle','recast','duration_ms','windup_multiplier',
      'cooldown_modifier','cooldown_scale','ramp','lethal_indicator']
      .filter(k => spell[k] != null && spell[k] !== false && spell[k] !== 0);
    if (spell.cost && !Array.isArray(spell.cost)) policies.unshift('cost');
    const header = policies.length ? `<details class="sg-info"><summary>施法設定　${policies.join(' · ')}</summary>
        ${policies.map(k => `<div class="sg-detail"><b>${k}</b><code>${show(spell[k])}</code></div>`).join('')}
      </details>` : '';
    return `<section class="skill-graph" data-skill-graph="${esc(key)}">
      <div class="sg-heading"><strong>技能流程圖</strong><span>${esc(key)} · V3${preview?" 草案":""}</span></div>
      <div class="sg-caption">依來源展開各條路徑。點選一列可查看系統交互、條件與參數。</div>
      ${header}<ol>${children(null).map(draw).join('')}</ol></section>`;
  };
})();
