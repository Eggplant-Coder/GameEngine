// Judgment: web-lol-main's garen-spin-particles and particle-color-product,
// with one instanced draw per emitter. All timing comes from the displayed match.
const GarenSpin = (() => {
  const T = THREE;
  const hz = 60;
  const ticksToFrames = RiftContent.tick_ms * hz / 1000;
  const profiles = GarenSpinData.profiles;
  const duration = RiftContent.abilities.find(kit => kit.key === 'garen').spells[3].stats.duration[0];
  const tail = Math.max(...profiles.map(p => p.linger));

  // The source uses the same indexed random value for every axis of a channel.
  function chance(seed, ordinal, channel) {
    const stream = seed ^ Math.imul(channel, 0x27d4eb2d);
    let n = Math.imul(stream ^ Math.imul(ordinal, 0x85ebca6b), 0x7feb352d);
    n = Math.imul(n ^ (n >>> 16), 0x846ca68b);
    return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
  }

  function sample(curve, time, axis) {
    const { times, values } = curve;
    if (!times.length) return curve.single ?? 1;
    const value = i => axis === undefined ? values[i] : values[i][axis];
    if (time <= times[0]) return value(0);
    for (let i = 1; i < times.length; i++) {
      if (time > times[i]) continue;
      const fraction = (time - times[i - 1]) / (times[i] - times[i - 1]);
      return value(i - 1) + fraction * (value(i) - value(i - 1));
    }
    return value(times.length - 1);
  }

  // Precompute all births for a cast. Seeking, pauses and frame drops then
  // sample the same particles, with no per-frame random draws or integration.
  function births(p, slot, start) {
    const seed = slot ^ Math.imul(start, 0x9e3779b9) ^ Math.imul(p.index + 1, 0x85ebca6b);
    const count = Math.floor(p.rate * (p.emitterLifetime ?? duration));
    return Array.from({ length: count }, (_, i) => {
      const ordinal = i + 1;
      const birth = (field, channel) => {
        const u = chance(seed, ordinal, channel);
        const values = Array.isArray(field.value) ? field.value : [field.value];
        return values.map((v, axis) => {
          const table = field.probabilities?.[axis];
          return table ? v * sample(table, u) : v;
        });
      };
      return {
        frame: Math.ceil(p.delay * hz) + (ordinal === 1 ? 1 : Math.ceil(ordinal * hz / p.rate)),
        life: birth(p.life, 1)[0],
        rotation: birth(p.rotation, 2),
        velocity: birth(p.velocity, 3),
        spin: birth(p.rotationalVelocity, 4),
        scroll: birth(p.scroll, 5)
      };
    });
  }

  function material(p, textures, white) {
    return new T.ShaderMaterial({
      name: 'Judgment ' + p.name,
      uniforms: {
        sourceTexture: { value: textures.get(p.texture) },
        particleColorTexture: { value: textures.get(p.colorLookup.texture) ?? white }
      },
      vertexShader: `
        attribute vec4 tint;
        attribute vec4 uvOffsetLookup;
        varying vec4 particleColor;
        varying vec2 sourceUv;
        varying vec2 colorUv;
        void main() {
          particleColor = tint;
          sourceUv = uv + uvOffsetLookup.xy;
          colorUv = uvOffsetLookup.zw;
          gl_Position = projectionMatrix * modelViewMatrix * instanceMatrix * vec4(position, 1.0);
        }`,
      fragmentShader: `
        uniform sampler2D sourceTexture;
        uniform sampler2D particleColorTexture;
        varying vec4 particleColor;
        varying vec2 sourceUv;
        varying vec2 colorUv;
        void main() {
          gl_FragColor = texture2D(sourceTexture, sourceUv) * particleColor
                       * texture2D(particleColorTexture, colorUv);
        }`,
      transparent: true, depthWrite: false, depthTest: true, toneMapped: false,
      side: T.DoubleSide, forceSinglePass: true, blending: T.CustomBlending,
      blendEquation: T.AddEquation, blendSrc: T.SrcAlphaFactor,
      blendDst: p.blend === 4 ? T.OneFactor : T.OneMinusSrcAlphaFactor
    });
  }

  class Emitter {
    constructor(profile, source, shader) {
      this.p = profile;
      // Only the instance attributes vary between emitters and champions.
      const geometry = new T.BufferGeometry();
      geometry.setIndex(source.index);
      geometry.setAttribute('position', source.attributes.position);
      geometry.setAttribute('uv', source.attributes.uv);
      const capacity = Math.ceil(profile.rate * (profile.emitterLifetime ?? duration));
      this.tint = new T.InstancedBufferAttribute(new Float32Array(capacity * 4), 4);
      this.uv = new T.InstancedBufferAttribute(new Float32Array(capacity * 4), 4);
      geometry.setAttribute('tint', this.tint);
      geometry.setAttribute('uvOffsetLookup', this.uv);
      this.mesh = new T.InstancedMesh(geometry, shader, capacity);
      this.mesh.name = shader.name;
      this.mesh.renderOrder = profile.renderOrder;
      this.mesh.frustumCulled = false;
      this.mesh.count = 0;
      this.transform = new T.Object3D();
    }

    update(frame, stop) {
      const { p, mesh, transform } = this;
      let count = 0;
      for (const particle of this.particles) {
        if (particle.frame > frame || particle.frame >= stop) break;
        const age = (frame - particle.frame) / hz;
        if (age >= particle.life || (frame >= stop && age >= p.linger)) continue;
        const phase = age / particle.life;
        const { rotation, velocity, spin, scroll } = particle;
        for (let axis = 0; axis < 3; axis++) {
          transform.position.setComponent(axis, p.offset[axis] + velocity[axis] * age);
          const dimension = p.uniformScale ? 0 : axis;
          const factor = p.scale.dynamics ? sample(p.scale.dynamics, phase, dimension)
                                         : p.scale.constantValue[dimension];
          // The source GLB embeds 0.01 scale, while quad dimensions are in game units.
          const units = p.kind === 'mesh' ? 100 : 1;
          transform.scale.setComponent(axis, units * p.birthScale[dimension] * factor);
        }
        transform.rotation.set(
          T.MathUtils.degToRad(rotation[0] + spin[0] * age),
          T.MathUtils.degToRad(rotation[1] + spin[1] * age),
          T.MathUtils.degToRad(rotation[2] + spin[2] * age), 'YXZ');
        transform.updateMatrix();
        mesh.setMatrixAt(count, transform.matrix);
        this.tint.setXYZW(count, sample(p.color, phase, 0), sample(p.color, phase, 1),
                          sample(p.color, phase, 2), sample(p.color, phase, 3));
        // All six profiles use lifetime on U and constant 1 on V.
        this.uv.setXYZW(count, scroll[0] * age, scroll[1] * age, phase, 1);
        count++;
      }
      mesh.count = count;
      mesh.visible = count > 0;
      if (count) {
        this.tint.needsUpdate = this.uv.needsUpdate = mesh.instanceMatrix.needsUpdate = true;
      }
      return count;
    }
  }

  return class {
    constructor(scene) {
      this.scene = scene;
      this.slots = new Map();
      this.count = 0;
    }

    async load(renderer) {
      const textures = new Map();
      const loader = new T.TextureLoader();
      const bytes = Uint8Array.from(atob(GarenSpinData.mesh), c => c.charCodeAt(0));
      const [model] = await Promise.all([
        new ThreeRift.loader.GLTFLoader().parseAsync(bytes.buffer, ''),
        ...Object.entries(GarenSpinData.images).map(async ([key, data]) => {
          const tex = await loader.loadAsync('data:image/png;base64,' + data);
          tex.flipY = tex.generateMipmaps = false;
          tex.colorSpace = T.NoColorSpace;
          tex.minFilter = tex.magFilter = T.LinearFilter;
          tex.wrapS = tex.wrapT = profiles.some(p => p.colorLookup.texture === key)
            ? T.ClampToEdgeWrapping : T.RepeatWrapping;
          renderer.initTexture(tex);
          textures.set(key, tex);
        })
      ]);
      let spinMesh;
      model.scene.traverse(node => {
        if (!node.isMesh) return;
        spinMesh = node.geometry;
        node.material.dispose();
      });
      if (!spinMesh) throw Error('Missing Judgment mesh');
      const quad = new T.PlaneGeometry(2, 2);
      const uv = quad.attributes.uv;
      for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getY(i), 1 - uv.getX(i));
      const white = new T.DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1);
      white.needsUpdate = true;
      this.assets = profiles.map(p => ({
        source: p.kind === 'mesh' ? spinMesh : quad,
        shader: material(p, textures, white)
      }));
    }

    createSlot() {
      const root = new T.Group();
      const emitters = profiles.map((p, i) => {
        const { source, shader } = this.assets[i];
        const emitter = new Emitter(p, source, shader);
        root.add(emitter.mesh);
        return emitter;
      });
      this.scene.add(root);
      return { root, emitters, active: false };
    }

    reset() {
      for (const fx of this.slots.values()) {
        fx.active = fx.root.visible = false;
      }
      this.count = 0;
    }

    // The body and emitters share one visible spin interval on DisplayTick.
    observe(frame, actors, spins) {
      for (const fx of this.slots.values()) fx.seen = false;
      for (const u of frame.units) {
        if (u.champion !== 'Garen' || u.hp <= 0) continue;
        const slot = u.id.slot;
        const spin = spins.get(RiftView.entityKey(u.id));
        let fx = this.slots.get(slot);
        if (!fx && !spin) continue;
        if (!fx) {
          fx = this.createSlot();
          this.slots.set(slot, fx);
        }
        fx.seen = true;
        if (spin && (!fx.active || fx.stop !== Infinity || fx.generation !== u.id.generation ||
                     fx.start !== spin.start * ticksToFrames)) {
          fx.start = spin.start * ticksToFrames;
          fx.stop = Infinity;
          fx.generation = u.id.generation;
          fx.active = true;
          fx.root.rotation.y = actors.get(RiftView.entityKey(u.id))?.lastHeading ?? 0;
          for (const emitter of fx.emitters) {
            emitter.particles = births(emitter.p, slot, Math.round(fx.start));
          }
        } else if (!spin && fx.active && fx.stop === Infinity) {
          fx.stop = frame.sampleTick * ticksToFrames;
        }
      }
      for (const fx of this.slots.values()) {
        if (!fx.seen || frame.tick * ticksToFrames > fx.stop + tail * hz) {
          fx.active = fx.root.visible = false;
        }
      }
    }

    draw(tick, actors) {
      this.count = 0;
      const now = tick * ticksToFrames;
      for (const [slot, fx] of this.slots) {
        const actor = actors.get(fx.generation === 1 ? slot : slot + ':' + fx.generation);
        fx.root.visible = fx.active && !!actor?.root.visible;
        if (!fx.root.visible) continue;
        fx.root.position.copy(actor.root.position);
        for (const emitter of fx.emitters) {
          this.count += emitter.update(now - fx.start, fx.stop - fx.start);
        }
      }
    }
  };
})();
