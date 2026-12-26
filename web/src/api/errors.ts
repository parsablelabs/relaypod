import { Data } from "effect";

export class NetworkError extends Data.TaggedError("NetworkError")<{
  readonly message: string;
  readonly url?: string;
  readonly cause?: unknown;
}> {}

export class AuthError extends Data.TaggedError("AuthError")<{
  readonly status: number;
  readonly message: string;
}> {}

export class ApiError extends Data.TaggedError("ApiError")<{
  readonly status: number;
  readonly message: string;
}> {}

export class DecodeError extends Data.TaggedError("DecodeError")<{
  readonly message: string;
  readonly cause?: unknown;
}> {}

export class HostError extends Data.TaggedError("HostError")<{
  readonly command: string;
  readonly message: string;
  readonly cause?: unknown;
}> {}

export class UnsupportedCapabilityError extends Data.TaggedError(
  "UnsupportedCapabilityError",
)<{
  readonly capability: string;
  readonly message: string;
}> {}

export type WorkspaceApiError =
  | NetworkError
  | AuthError
  | ApiError
  | DecodeError;

export type HostApiError =
  | HostError
  | DecodeError
  | UnsupportedCapabilityError;
