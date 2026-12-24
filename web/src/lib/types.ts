// The engine's types, generated from Rust by its tests.
export type { Does } from './gen/Does';
export type { Effect } from './gen/Effect';
export type { Entry } from './gen/Entry';
export type { Factory } from './gen/Factory';
export type { Package } from './gen/Package';
export type { Process } from './gen/Process';
export type { Signal } from './gen/Signal';
export type { Status } from './gen/Status';
export type { Step } from './gen/Step';
export type { Target } from './gen/Target';

/** How a step is drawn on a thread. */
export type BeadState = 'passed' | 'running' | 'waiting' | 'ready' | 'ahead';
