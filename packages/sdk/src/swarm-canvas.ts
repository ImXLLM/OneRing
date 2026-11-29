/** Independent MAIRON wire DTOs; not OpenHands/Eigent wire compatibility.
 * JSON types alone do not validate, authenticate, or authorize incoming data.
 */
export type SwarmWorkerRole =
  | "architectCoder"
  | "limbOperator"
  | "quantTreasuryAnalyst"
  | "researchSynthesizer";

export type SwarmCapability =
  | "codeSynthesis"
  | "astAudit"
  | "testVerification"
  | "browserExecution"
  | "androidAdb"
  | "mcpExecution"
  | "walkForwardBacktest"
  | "base8453EscrowCheck"
  | "ledgerCheck"
  | "documentSynthesis"
  | "historicalEraSynthesis";

export type SwarmTaskStatus = "pending" | "running" | "succeeded" | "failed";

export interface SwarmTaskNode {
  id: string;
  title: string;
  role: SwarmWorkerRole;
  capability: SwarmCapability;
  dependencies: string[];
  status: SwarmTaskStatus;
  assignedWorkerId: string | null;
}

export interface SwarmWorker {
  id: string;
  role: SwarmWorkerRole;
  /** Integer 0–100; null is unknown. The backend must verify provenance. */
  reaScore: number | null;
}

/** Metadata only. contentSha256 is lowercase SHA-256 hex of separately stored bytes. */
export interface ArtifactHandoffEnvelope {
  artifactId: string;
  sourceTaskId: string;
  sourceWorkerId: string;
  targetTaskId: string;
  contentSha256: string;
  sizeBytes: number;
}

export interface SwarmCanvasSnapshot {
  canvasId: string;
  minimumReaScore: number;
  workers: SwarmWorker[];
  tasks: SwarmTaskNode[];
  handoffs: ArtifactHandoffEnvelope[];
}

export interface SwarmDispatch {
  taskId: string;
  workerId: string;
}
