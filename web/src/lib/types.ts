// The engine's types, generated from Rust by its tests.
export type { Act } from './gen/Act';
export type { Change } from './gen/Change';
export type { Does } from './gen/Does';
export type { Effect } from './gen/Effect';
export type { Entry } from './gen/Entry';
export type { Draft } from './gen/Draft';
export type { Factory } from './gen/Factory';
export type { Folder } from './gen/Folder';
export type { Listed } from './gen/Listed';
export type { Line } from './gen/Line';
export type { Package } from './gen/Package';
export type { Process } from './gen/Process';
export type { Run } from './gen/Run';
export type { Setting } from './gen/Setting';
export type { Signal } from './gen/Signal';
export type { Standing } from './gen/Standing';
export type { Status } from './gen/Status';
export type { Step } from './gen/Step';
export type { Target } from './gen/Target';

export type { TextFile } from './gen/TextFile';

/** The work of a factory, and whether this browser may steer it. */
export interface Work {
	may_act: boolean;
	standing: import('./gen/Standing').Standing;
}

/** How a step is drawn on a thread. */
export type BeadState = 'passed' | 'running' | 'waiting' | 'ready' | 'ahead';
