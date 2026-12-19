/** Zero-dependency synchronous schema validator matching the project's Zod subset. */

export const NEVER: never = Symbol('fast-schema.never') as never;

export interface SchemaIssue {
  path: (string | number)[];
  message: string;
}

export class FastSchemaError extends Error {
  readonly issues: SchemaIssue[];
  constructor(issues: SchemaIssue[]) {
    super(issues[0]?.message ?? 'Invalid input');
    this.name = 'FastSchemaError';
    this.issues = issues;
  }
}

export type SafeParseResult<T> =
  | { success: true; data: T }
  | { success: false; error: FastSchemaError };

const FAIL = Symbol('fast-schema.fail');
type Fail = typeof FAIL;

interface ParseCtx {
  trackPath: boolean;
  path: (string | number)[];
  message: string;
}

const fastCtx: ParseCtx = { trackPath: false, path: [], message: 'Invalid input' };

function setFailure(ctx: ParseCtx, message: string): Fail {
  if (ctx.trackPath && !ctx.message) ctx.message = message;
  return FAIL;
}

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}

export abstract class ZodType<out T = unknown> {
  declare readonly _output: T;
  readonly _mutates: boolean = false;
  readonly _isOptional: boolean = false;
  readonly _hasDefault: boolean = false;
  readonly _literalValue?: unknown;
  readonly _hasLiteral?: boolean;

  abstract _parse(v: unknown, ctx: ParseCtx): T | Fail;

  _parseDefault(): T {
    throw new Error('Schema has no default');
  }

  safeParse(v: unknown): SafeParseResult<T> {
    fastCtx.trackPath = false;
    const out = this._parse(v, fastCtx);
    if (out !== FAIL) return { success: true, data: out as T };
    const diag: ParseCtx = { trackPath: true, path: [], message: '' };
    this._parse(v, diag);
    return {
      success: false,
      error: new FastSchemaError([
        { path: diag.path.reverse(), message: diag.message || 'Invalid input' },
      ]),
    };
  }

  parse(v: unknown): T {
    const res = this.safeParse(v);
    if (!res.success) throw res.error;
    return res.data;
  }

  optional(): ZodType<T | undefined> {
    return new OptionalSchema(this);
  }

  nullable(): ZodType<T | null> {
    return new NullableSchema(this);
  }

  default(value: NoInfer<T>): ZodType<T> {
    return new DefaultSchema(this, value);
  }

  refine<U extends T>(check: (v: T) => v is U, message?: string): RefinedSchema<U>;
  refine(check: (v: T) => boolean, message?: string): RefinedSchema<T>;
  refine(check: (v: T) => boolean, message = 'Invalid value'): RefinedSchema<T> {
    return new RefinedSchema(this, check as (v: unknown) => boolean, message);
  }

  transform<U>(
    fn: (v: T, ctx: { addIssue: (issue: { code?: string; message?: string }) => void }) => U
  ): ZodType<U> {
    return new TransformSchema(this, fn as (v: unknown, ctx: { addIssue: (issue: { code?: string; message?: string }) => void }) => U);
  }
}

class OptionalSchema<T> extends ZodType<T | undefined> {
  override readonly _isOptional = true;
  override readonly _mutates: boolean;
  constructor(private readonly inner: ZodType<T>) {
    super();
    this._mutates = inner._mutates;
  }
  _parse(v: unknown, ctx: ParseCtx): T | undefined | Fail {
    if (v === undefined) return undefined;
    return this.inner._parse(v, ctx);
  }
}

class NullableSchema<T> extends ZodType<T | null> {
  override readonly _isOptional: boolean;
  override readonly _hasDefault: boolean;
  override readonly _mutates: boolean;
  constructor(private readonly inner: ZodType<T>) {
    super();
    this._isOptional = inner._isOptional;
    this._hasDefault = inner._hasDefault;
    this._mutates = inner._mutates;
  }
  override _parseDefault(): T | null {
    return this.inner._parseDefault();
  }
  _parse(v: unknown, ctx: ParseCtx): T | null | Fail {
    if (v === null) return null;
    return this.inner._parse(v, ctx);
  }
}

class DefaultSchema<T> extends ZodType<T> {
  override readonly _isOptional = true;
  override readonly _hasDefault = true;
  override readonly _mutates = true;
  constructor(
    private readonly inner: ZodType<T>,
    private readonly fallback: T
  ) {
    super();
  }
  override _parseDefault(): T {
    return (Array.isArray(this.fallback) ? [...this.fallback] : this.fallback) as T;
  }
  _parse(v: unknown, ctx: ParseCtx): T | Fail {
    if (v === undefined) return this._parseDefault();
    return this.inner._parse(v, ctx);
  }
}

class RefinedSchema<out T> extends ZodType<T> {
  override readonly _isOptional: boolean;
  override readonly _hasDefault: boolean;
  override readonly _mutates: boolean;
  constructor(
    readonly inner: ZodType<unknown>,
    private readonly check: (v: unknown) => boolean,
    private readonly message: string
  ) {
    super();
    this._isOptional = inner._isOptional;
    this._hasDefault = inner._hasDefault;
    this._mutates = inner._mutates;
  }
  override _parseDefault(): T {
    return this.inner._parseDefault() as T;
  }
  _parse(v: unknown, ctx: ParseCtx): T | Fail {
    const out = this.inner._parse(v, ctx);
    if (out === FAIL) return FAIL;
    if (!this.check(out)) return setFailure(ctx, this.message);
    return out as T;
  }
  safeExtend<E extends Record<string, ZodType<any>>>(
    extra: E
  ): ZodType<T & InferShape<E>> {
    if (!(this.inner instanceof ObjectSchema)) {
      throw new Error('safeExtend requires an object schema');
    }
    const extended = this.inner.extend(extra);
    return new RefinedSchema(
      extended as unknown as ZodType<T & InferShape<E>>,
      this.check,
      this.message
    );
  }
}

class TransformSchema<out U> extends ZodType<U> {
  override readonly _isOptional: boolean;
  override readonly _hasDefault: boolean;
  override readonly _mutates = true;
  constructor(
    private readonly inner: ZodType<unknown>,
    private readonly fn: (
      v: unknown,
      ctx: { addIssue: (issue: { code?: string; message?: string }) => void }
    ) => U
  ) {
    super();
    this._isOptional = inner._isOptional;
    this._hasDefault = inner._isOptional || inner._hasDefault;
  }
  override _parseDefault(): U {
    const out = this._parse(undefined, fastCtx);
    if (out === FAIL) throw new Error('Default transform failed');
    return out as U;
  }
  _parse(v: unknown, ctx: ParseCtx): U | Fail {
    const out = this.inner._parse(v, ctx);
    if (out === FAIL) return FAIL;
    let failed = false;
    let msg = 'Transform failed';
    const res = this.fn(out, {
      addIssue(issue) {
        failed = true;
        if (issue.message) msg = issue.message;
      },
    });
    if (failed || (res as unknown) === NEVER) return setFailure(ctx, msg);
    return res;
  }
}

class UnknownSchema extends ZodType<unknown> {
  _parse(v: unknown): unknown {
    return v;
  }
}

class NullSchema extends ZodType<null> {
  _parse(v: unknown, ctx: ParseCtx): null | Fail {
    return v === null ? null : setFailure(ctx, 'Expected null');
  }
}

class BooleanSchema extends ZodType<boolean> {
  _parse(v: unknown, ctx: ParseCtx): boolean | Fail {
    return typeof v === 'boolean' ? v : setFailure(ctx, 'Expected boolean');
  }
}

class LiteralSchema<T extends string | number | boolean | null> extends ZodType<T> {
  override readonly _literalValue: T;
  override readonly _hasLiteral = true;
  constructor(value: T) {
    super();
    this._literalValue = value;
  }
  _parse(v: unknown, ctx: ParseCtx): T | Fail {
    return v === this._literalValue ? (v as T) : setFailure(ctx, 'Invalid literal');
  }
}

class NumberSchema extends ZodType<number> {
  constructor(
    private readonly isInt = false,
    private readonly minVal = -Infinity,
    private readonly minExclusive = false,
    private readonly maxVal = Infinity,
    private readonly maxExclusive = false
  ) {
    super();
  }
  _parse(v: unknown, ctx: ParseCtx): number | Fail {
    if (typeof v !== 'number' || !Number.isFinite(v)) return setFailure(ctx, 'Expected number');
    if (this.isInt && !Number.isSafeInteger(v)) return setFailure(ctx, 'Expected integer');
    if (this.minExclusive ? !(v > this.minVal) : v < this.minVal)
      return setFailure(ctx, 'Number too small');
    if (this.maxExclusive ? !(v < this.maxVal) : v > this.maxVal)
      return setFailure(ctx, 'Number too large');
    return v;
  }
  int(): NumberSchema {
    return new NumberSchema(true, this.minVal, this.minExclusive, this.maxVal, this.maxExclusive);
  }
  finite(): NumberSchema {
    return this;
  }
  nonnegative(): NumberSchema {
    return this.min(0);
  }
  positive(): NumberSchema {
    return new NumberSchema(
      this.isInt,
      this.minVal > 0 ? this.minVal : 0,
      this.minVal > 0 ? this.minExclusive : true,
      this.maxVal,
      this.maxExclusive
    );
  }
  min(n: number): NumberSchema {
    if (n > this.minVal) return new NumberSchema(this.isInt, n, false, this.maxVal, this.maxExclusive);
    return this;
  }
  max(n: number): NumberSchema {
    if (n < this.maxVal)
      return new NumberSchema(this.isInt, this.minVal, this.minExclusive, n, false);
    return this;
  }
  lt(n: number): NumberSchema {
    if (n < this.maxVal || (n === this.maxVal && !this.maxExclusive))
      return new NumberSchema(this.isInt, this.minVal, this.minExclusive, n, true);
    return this;
  }
}

type StringOp =
  | { kind: 'trim' }
  | { kind: 'lower' }
  | { kind: 'min'; n: number }
  | { kind: 'max'; n: number }
  | { kind: 'regex'; re: RegExp };

class StringSchema extends ZodType<string> {
  override readonly _mutates: boolean;
  constructor(private readonly ops: readonly StringOp[] = []) {
    super();
    this._mutates = ops.some((o) => o.kind === 'trim' || o.kind === 'lower');
  }
  _parse(v: unknown, ctx: ParseCtx): string | Fail {
    if (typeof v !== 'string') return setFailure(ctx, 'Expected string');
    let s = v;
    const ops = this.ops;
    for (let i = 0; i < ops.length; i++) {
      const op = ops[i];
      if (op.kind === 'trim') s = s.trim();
      else if (op.kind === 'lower') s = s.toLowerCase();
      else if (op.kind === 'min') {
        if (s.length < op.n) return setFailure(ctx, 'String too short');
      } else if (op.kind === 'max') {
        if (s.length > op.n) return setFailure(ctx, 'String too long');
      } else if (!op.re.test(s)) return setFailure(ctx, 'String failed pattern');
    }
    return s;
  }
  trim(): StringSchema {
    return new StringSchema([...this.ops, { kind: 'trim' }]);
  }
  toLowerCase(): StringSchema {
    return new StringSchema([...this.ops, { kind: 'lower' }]);
  }
  min(n: number): StringSchema {
    return new StringSchema([...this.ops, { kind: 'min', n }]);
  }
  max(n: number): StringSchema {
    return new StringSchema([...this.ops, { kind: 'max', n }]);
  }
  regex(re: RegExp): StringSchema {
    return new StringSchema([...this.ops, { kind: 'regex', re }]);
  }
}

class EnumSchema<T extends string> extends ZodType<T> {
  private readonly set: Set<string>;
  private readonly a?: string;
  private readonly b?: string;
  private readonly c?: string;
  private readonly len: number;
  constructor(values: readonly T[]) {
    super();
    this.len = values.length;
    this.a = values[0];
    this.b = values[1];
    this.c = values[2];
    this.set = new Set(values);
  }
  _parse(v: unknown, ctx: ParseCtx): T | Fail {
    if (typeof v !== 'string') return setFailure(ctx, 'Expected enum string');
    if (this.len === 2) {
      return v === this.a || v === this.b ? (v as T) : setFailure(ctx, 'Invalid enum value');
    }
    if (this.len === 3) {
      return v === this.a || v === this.b || v === this.c
        ? (v as T)
        : setFailure(ctx, 'Invalid enum value');
    }
    return this.set.has(v) ? (v as T) : setFailure(ctx, 'Invalid enum value');
  }
}

class CustomSchema<T> extends ZodType<T> {
  constructor(private readonly pred: (v: unknown) => boolean) {
    super();
  }
  _parse(v: unknown, ctx: ParseCtx): T | Fail {
    return this.pred(v) ? (v as T) : setFailure(ctx, 'Custom validation failed');
  }
}

class ArraySchema<T> extends ZodType<T[]> {
  override readonly _mutates: boolean;
  constructor(
    private readonly item: ZodType<T>,
    private readonly minLen = 0,
    private readonly maxLen = Infinity
  ) {
    super();
    this._mutates = item._mutates;
  }
  _parse(v: unknown, ctx: ParseCtx): T[] | Fail {
    if (!Array.isArray(v)) return setFailure(ctx, 'Expected array');
    const len = v.length;
    if (len < this.minLen || len > this.maxLen) return setFailure(ctx, 'Invalid array length');
    const item = this.item;
    if (!item._mutates) {
      for (let i = 0; i < len; i++) {
        if (item._parse(v[i], ctx) === FAIL) {
          if (ctx.trackPath) ctx.path.push(i);
          return FAIL;
        }
      }
      return v as T[];
    }
    let out: T[] | null = null;
    for (let i = 0; i < len; i++) {
      const orig = v[i];
      const parsed = item._parse(orig, ctx);
      if (parsed === FAIL) {
        if (ctx.trackPath) ctx.path.push(i);
        return FAIL;
      }
      if (out !== null) {
        out[i] = parsed as T;
      } else if (parsed !== orig) {
        out = v.slice() as T[];
        out[i] = parsed as T;
      }
    }
    return out ?? (v as T[]);
  }
  min(n: number): ArraySchema<T> {
    return new ArraySchema(this.item, Math.max(this.minLen, n), this.maxLen);
  }
  max(n: number): ArraySchema<T> {
    return new ArraySchema(this.item, this.minLen, Math.min(this.maxLen, n));
  }
  length(n: number): ArraySchema<T> {
    return new ArraySchema(this.item, n, n);
  }
}

class TupleSchema<T extends readonly ZodType<any>[]> extends ZodType<{
  [K in keyof T]: T[K] extends ZodType<infer U> ? U : never;
}> {
  override readonly _mutates: boolean;
  constructor(private readonly items: T) {
    super();
    this._mutates = items.some((s) => s._mutates);
  }
  _parse(v: unknown, ctx: ParseCtx) {
    if (!Array.isArray(v) || v.length !== this.items.length)
      return setFailure(ctx, 'Invalid tuple');
    let out: unknown[] | null = null;
    for (let i = 0; i < this.items.length; i++) {
      const orig = v[i];
      const parsed = this.items[i]._parse(orig, ctx);
      if (parsed === FAIL) {
        if (ctx.trackPath) ctx.path.push(i);
        return FAIL;
      }
      if (out !== null) out[i] = parsed;
      else if (parsed !== orig) {
        out = v.slice();
        out[i] = parsed;
      }
    }
    return (out ?? v) as { [K in keyof T]: T[K] extends ZodType<infer U> ? U : never };
  }
}

class RecordSchema<K extends string, V> extends ZodType<Record<K, V>> {
  override readonly _mutates: boolean;
  constructor(
    private readonly keySchema: ZodType<K>,
    private readonly valSchema: ZodType<V>
  ) {
    super();
    this._mutates = keySchema._mutates || valSchema._mutates;
  }
  _parse(v: unknown, ctx: ParseCtx): Record<K, V> | Fail {
    if (!isPlainObject(v)) return setFailure(ctx, 'Expected object');
    let out: Record<string, unknown> | null = null;
    for (const k in v) {
      if (!Object.hasOwn(v, k)) continue;
      const pk = this.keySchema._parse(k, ctx);
      if (pk === FAIL) {
        if (ctx.trackPath) ctx.path.push(k);
        return FAIL;
      }
      const orig = v[k];
      const pv = this.valSchema._parse(orig, ctx);
      if (pv === FAIL) {
        if (ctx.trackPath) ctx.path.push(k);
        return FAIL;
      }
      if (out !== null) {
        out[pk as string] = pv;
      } else if (pk !== k || pv !== orig) {
        out = { ...v };
        if (pk !== k) delete out[k];
        out[pk as string] = pv;
      }
    }
    return (out ?? v) as Record<K, V>;
  }
}

type OptionalKeys<S extends Record<string, ZodType<any>>> = {
  [K in keyof S]: undefined extends S[K]['_output'] ? K : never;
}[keyof S];
type RequiredKeys<S extends Record<string, ZodType<any>>> = Exclude<keyof S, OptionalKeys<S>>;
type Prettify<T> = { [K in keyof T]: T[K] } & {};
type InferShape<S extends Record<string, ZodType<any>>> = Prettify<
  { [K in RequiredKeys<S>]: S[K]['_output'] } & { [K in OptionalKeys<S>]?: S[K]['_output'] }
>;

class ObjectSchema<S extends Record<string, ZodType<any>>> extends ZodType<InferShape<S>> {
  override readonly _mutates: boolean;
  private readonly reqKeys: string[] = [];
  private readonly reqSchemas: ZodType<any>[] = [];
  private readonly optKeys: string[] = [];
  private readonly optSchemas: ZodType<any>[] = [];
  private readonly allKeys: string[];
  private readonly hasDefaults: boolean;

  constructor(
    readonly shape: S,
    private readonly strict: boolean
  ) {
    super();
    const keys = Object.keys(shape);
    this.allKeys = keys;
    let mutates = !strict;
    let hasDefaults = false;
    for (let i = 0; i < keys.length; i++) {
      const k = keys[i];
      const s = shape[k];
      if (s._mutates) mutates = true;
      if (s._hasDefault) hasDefaults = true;
      if (s._isOptional) {
        this.optKeys.push(k);
        this.optSchemas.push(s);
      } else {
        this.reqKeys.push(k);
        this.reqSchemas.push(s);
      }
    }
    this._mutates = mutates;
    this.hasDefaults = hasDefaults;
  }

  _parse(v: unknown, ctx: ParseCtx): InferShape<S> | Fail {
    if (!isPlainObject(v)) return setFailure(ctx, 'Expected object');
    const reqKeys = this.reqKeys;
    const reqSchemas = this.reqSchemas;
    const reqLen = reqKeys.length;
    const optKeys = this.optKeys;
    const optSchemas = this.optSchemas;
    const optLen = optKeys.length;

    if (this.strict) {
      if (optLen === 0 && !this._mutates) {
        let count = 0;
        for (const _ in v) if (++count > reqLen) return setFailure(ctx, 'Unexpected key');
        if (count !== reqLen) return setFailure(ctx, 'Missing key');
        for (let i = 0; i < reqLen; i++) {
          const k = reqKeys[i];
          const val = v[k];
          if (val === undefined && !Object.hasOwn(v, k)) {
            if (ctx.trackPath) ctx.path.push(k);
            return setFailure(ctx, 'Missing key');
          }
          if (reqSchemas[i]._parse(val, ctx) === FAIL) {
            if (ctx.trackPath) ctx.path.push(k);
            return FAIL;
          }
        }
        return v as InferShape<S>;
      }
      let out: Record<string, unknown> | null = null;
      let expectedCount = reqLen;
      for (let i = 0; i < reqLen; i++) {
        const k = reqKeys[i];
        const orig = v[k];
        if (orig === undefined && !Object.hasOwn(v, k)) {
          if (ctx.trackPath) ctx.path.push(k);
          return setFailure(ctx, 'Missing key');
        }
        const parsed = reqSchemas[i]._parse(orig, ctx);
        if (parsed === FAIL) {
          if (ctx.trackPath) ctx.path.push(k);
          return FAIL;
        }
        if (out !== null) out[k] = parsed;
        else if (parsed !== orig) {
          out = { ...v };
          out[k] = parsed;
        }
      }
      for (let i = 0; i < optLen; i++) {
        const k = optKeys[i];
        const schema = optSchemas[i];
        if (Object.hasOwn(v, k)) {
          expectedCount++;
          const orig = v[k];
          const parsed = schema._parse(orig, ctx);
          if (parsed === FAIL) {
            if (ctx.trackPath) ctx.path.push(k);
            return FAIL;
          }
          if (out !== null) out[k] = parsed;
          else if (parsed !== orig) {
            out = { ...v };
            out[k] = parsed;
          }
        } else if (schema._hasDefault) {
          out ??= { ...v };
          out[k] = schema._parseDefault();
        }
      }
      let total = 0;
      for (const _ in v) if (++total > expectedCount) return setFailure(ctx, 'Unexpected key');
      if (total !== expectedCount) return setFailure(ctx, 'Unexpected key count');
      return (out ?? v) as InferShape<S>;
    }

    // Non-strict object: validate declared keys and strip unknown keys.
    const result: Record<string, unknown> = {};
    for (let i = 0; i < reqLen; i++) {
      const k = reqKeys[i];
      const orig = v[k];
      if (orig === undefined && !Object.hasOwn(v, k)) {
        if (ctx.trackPath) ctx.path.push(k);
        return setFailure(ctx, 'Missing key');
      }
      const parsed = reqSchemas[i]._parse(orig, ctx);
      if (parsed === FAIL) {
        if (ctx.trackPath) ctx.path.push(k);
        return FAIL;
      }
      result[k] = parsed;
    }
    for (let i = 0; i < optLen; i++) {
      const k = optKeys[i];
      const schema = optSchemas[i];
      if (Object.hasOwn(v, k) && v[k] !== undefined) {
        const parsed = schema._parse(v[k], ctx);
        if (parsed === FAIL) {
          if (ctx.trackPath) ctx.path.push(k);
          return FAIL;
        }
        result[k] = parsed;
      } else if (schema._hasDefault) {
        result[k] = schema._parseDefault();
      }
    }
    void this.allKeys;
    void this.hasDefaults;
    return result as InferShape<S>;
  }

  extend<E extends Record<string, ZodType<any>>>(extra: E): ObjectSchema<Omit<S, keyof E> & E> {
    return new ObjectSchema(
      { ...this.shape, ...extra } as Omit<S, keyof E> & E,
      this.strict
    );
  }

  safeExtend<E extends Record<string, ZodType<any>>>(extra: E): ObjectSchema<Omit<S, keyof E> & E> {
    return this.extend(extra);
  }
}

class UnionSchema<T extends readonly ZodType<any>[]> extends ZodType<T[number]['_output']> {
  override readonly _mutates: boolean;
  constructor(private readonly options: T) {
    super();
    this._mutates = options.some((o) => o._mutates);
  }
  _parse(v: unknown, ctx: ParseCtx): T[number]['_output'] | Fail {
    const savedTrack = ctx.trackPath;
    ctx.trackPath = false;
    for (let i = 0; i < this.options.length; i++) {
      const res = this.options[i]._parse(v, ctx);
      if (res !== FAIL) {
        ctx.trackPath = savedTrack;
        return res;
      }
    }
    ctx.trackPath = savedTrack;
    return setFailure(ctx, 'No union variant matched');
  }
}

class DiscriminatedUnionSchema<T extends readonly ObjectSchema<any>[]> extends ZodType<
  T[number]['_output']
> {
  override readonly _mutates: boolean;
  private readonly map = new Map<unknown, ObjectSchema<any>>();
  constructor(
    private readonly key: string,
    options: T
  ) {
    super();
    this._mutates = options.some((o) => o._mutates);
    for (let i = 0; i < options.length; i++) {
      const opt = options[i];
      const field = opt.shape[key];
      if (field?._hasLiteral) this.map.set(field._literalValue, opt);
    }
  }
  _parse(v: unknown, ctx: ParseCtx): T[number]['_output'] | Fail {
    if (!isPlainObject(v)) return setFailure(ctx, 'Expected object');
    const branch = this.map.get(v[this.key]);
    if (!branch) {
      if (ctx.trackPath) ctx.path.push(this.key);
      return setFailure(ctx, 'Invalid discriminator');
    }
    return branch._parse(v, ctx);
  }
}

const UNKNOWN_SINGLETON = new UnknownSchema();
const NULL_SINGLETON = new NullSchema();
const BOOLEAN_SINGLETON = new BooleanSchema();
const NUMBER_SINGLETON = new NumberSchema();
const INT_SINGLETON = new NumberSchema(true);
const STRING_SINGLETON = new StringSchema();

export const z = {
  NEVER,
  unknown: (): ZodType<unknown> => UNKNOWN_SINGLETON,
  null: (): ZodType<null> => NULL_SINGLETON,
  boolean: (): ZodType<boolean> => BOOLEAN_SINGLETON,
  number: (): NumberSchema => NUMBER_SINGLETON,
  int: (): NumberSchema => INT_SINGLETON,
  string: (): StringSchema => STRING_SINGLETON,
  literal: <T extends string | number | boolean | null>(v: T): ZodType<T> => new LiteralSchema(v),
  enum: <const T extends readonly [string, ...string[]] | readonly string[]>(
    values: T
  ): ZodType<T[number]> => new EnumSchema(values),
  custom: <T>(pred: (v: unknown) => boolean): ZodType<T> => new CustomSchema<T>(pred),
  array: <T>(item: ZodType<T>): ArraySchema<T> => new ArraySchema(item),
  tuple: <T extends readonly [ZodType<any>, ...ZodType<any>[]]>(items: T): TupleSchema<T> =>
    new TupleSchema(items),
  record: <K extends string, V>(key: ZodType<K>, val: ZodType<V>): RecordSchema<K, V> =>
    new RecordSchema(key, val),
  object: <S extends Record<string, ZodType<any>>>(shape: S): ObjectSchema<S> =>
    new ObjectSchema(shape, false),
  strictObject: <S extends Record<string, ZodType<any>>>(shape: S): ObjectSchema<S> =>
    new ObjectSchema(shape, true),
  union: <T extends readonly [ZodType<any>, ...ZodType<any>[]]>(options: T): UnionSchema<T> =>
    new UnionSchema(options),
  discriminatedUnion: <T extends readonly [ObjectSchema<any>, ...ObjectSchema<any>[]]>(
    key: string,
    options: T
  ): DiscriminatedUnionSchema<T> => new DiscriminatedUnionSchema(key, options),
};

export namespace z {
  export type ZodType<T = unknown> = import('./fast-schema').ZodType<T>;
  export type output<S extends ZodType<any>> = S['_output'];
}
