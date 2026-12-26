import { Context, Effect, Either, Layer, Schedule, Schema, Stream } from "effect";
import {
  ApiError,
  AuthError,
  DecodeError,
  NetworkError,
  type WorkspaceApiError,
} from "./errors.js";
import {
  type AgentConfig,
  type ApprovalDecision,
  type Channel,
  ChannelSchema,
  type CreatedIdentity,
  CreatedIdentitySchema,
  type Identity,
  type IdentityKind,
  IdentitySchema,
  type Message,
  MessageSchema,
  type SearchHit,
  SearchHitSchema,
  type ServerInstructions,
  ServerInstructionsSchema,
  type ThreadView,
  ThreadViewSchema,
  type UnreadItem,
  UnreadItemSchema,
  type WsEvent,
  WsEventSchema,
} from "./schemas.js";

export interface WorkspaceEndpoint {
  readonly url: string;
  readonly token: string;
}

export interface CreateIdentityInput {
  readonly handle: string;
  readonly kind: IdentityKind;
  readonly agent_config?: AgentConfig | null;
}

export interface UpdateIdentityInput {
  readonly handle?: string | null;
  readonly agent_config?: AgentConfig | null;
}

export interface CreateChannelInput {
  readonly name: string;
  readonly description?: string;
}

export interface UpdateChannelInput {
  readonly name?: string | null;
  readonly description?: string | null;
  readonly archived?: boolean | null;
}

export interface PostMessageInput {
  readonly body: string;
  readonly parent_id?: string | null;
  readonly ack_unread_id?: string | null;
}

export interface SearchMessagesInput {
  readonly query: string;
  readonly channel?: string;
  readonly author?: string;
  readonly include_archived?: boolean;
  readonly limit?: number;
}

export interface WorkspaceApiService {
  readonly me: (
    endpoint: WorkspaceEndpoint,
  ) => Effect.Effect<Identity, WorkspaceApiError>;
  readonly getInstructions: (
    endpoint: WorkspaceEndpoint,
  ) => Effect.Effect<ServerInstructions, WorkspaceApiError>;
  readonly listIdentities: (
    endpoint: WorkspaceEndpoint,
  ) => Effect.Effect<ReadonlyArray<Identity>, WorkspaceApiError>;
  readonly createIdentity: (
    endpoint: WorkspaceEndpoint,
    input: CreateIdentityInput,
  ) => Effect.Effect<CreatedIdentity, WorkspaceApiError>;
  readonly updateIdentity: (
    endpoint: WorkspaceEndpoint,
    identityId: string,
    input: UpdateIdentityInput,
  ) => Effect.Effect<Identity, WorkspaceApiError>;
  readonly deleteIdentity: (
    endpoint: WorkspaceEndpoint,
    identityId: string,
  ) => Effect.Effect<void, WorkspaceApiError>;
  readonly regenerateIdentityToken: (
    endpoint: WorkspaceEndpoint,
    identityId: string,
  ) => Effect.Effect<CreatedIdentity, WorkspaceApiError>;
  readonly listChannels: (
    endpoint: WorkspaceEndpoint,
    includeArchived?: boolean,
  ) => Effect.Effect<ReadonlyArray<Channel>, WorkspaceApiError>;
  readonly createChannel: (
    endpoint: WorkspaceEndpoint,
    input: CreateChannelInput,
  ) => Effect.Effect<Channel, WorkspaceApiError>;
  readonly updateChannel: (
    endpoint: WorkspaceEndpoint,
    channelId: string,
    input: UpdateChannelInput,
  ) => Effect.Effect<Channel, WorkspaceApiError>;
  readonly deleteChannel: (
    endpoint: WorkspaceEndpoint,
    channelId: string,
  ) => Effect.Effect<void, WorkspaceApiError>;
  readonly listChannelMessages: (
    endpoint: WorkspaceEndpoint,
    channelId: string,
    limit?: number,
  ) => Effect.Effect<ReadonlyArray<Message>, WorkspaceApiError>;
  readonly postMessage: (
    endpoint: WorkspaceEndpoint,
    channelId: string,
    input: PostMessageInput,
  ) => Effect.Effect<Message, WorkspaceApiError>;
  readonly deleteMessage: (
    endpoint: WorkspaceEndpoint,
    messageId: string,
    expectedReplyCount?: number,
  ) => Effect.Effect<void, WorkspaceApiError>;
  readonly getThread: (
    endpoint: WorkspaceEndpoint,
    messageId: string,
  ) => Effect.Effect<ThreadView, WorkspaceApiError>;
  readonly unackMessage: (
    endpoint: WorkspaceEndpoint,
    messageId: string,
  ) => Effect.Effect<void, WorkspaceApiError>;
  readonly searchMessages: (
    endpoint: WorkspaceEndpoint,
    input: SearchMessagesInput,
  ) => Effect.Effect<ReadonlyArray<SearchHit>, WorkspaceApiError>;
  readonly listUnread: (
    endpoint: WorkspaceEndpoint,
  ) => Effect.Effect<ReadonlyArray<UnreadItem>, WorkspaceApiError>;
  readonly ackUnread: (
    endpoint: WorkspaceEndpoint,
    unreadId: string,
  ) => Effect.Effect<void, WorkspaceApiError>;
  readonly ackUnreadBatch: (
    endpoint: WorkspaceEndpoint,
    unreadIds: ReadonlyArray<string>,
  ) => Effect.Effect<ReadonlyArray<WorkspaceApiError>>;
  readonly resolveApproval: (
    endpoint: WorkspaceEndpoint,
    requestId: string,
    decision: ApprovalDecision,
  ) => Effect.Effect<void, WorkspaceApiError>;
  readonly streamEvents: (
    endpoint: WorkspaceEndpoint,
    options?: {
      readonly onStatus?: (status: "connected" | "reconnecting") => void;
      readonly onSender?: (
        send: ((payload: Record<string, unknown>) => boolean) | null,
      ) => void;
    },
  ) => Stream.Stream<WsEvent, WorkspaceApiError>;
}

export class WorkspaceApi extends Context.Tag("@relaypod/WorkspaceApi")<
  WorkspaceApi,
  WorkspaceApiService
>() {}

export function buildWsUrl(httpUrl: string): string {
  const trimmed = httpUrl.trim().replace(/\/+$/, "");
  if (trimmed.startsWith("https://")) {
    return `wss://${trimmed.slice("https://".length)}/api/ws`;
  }
  if (trimmed.startsWith("http://")) {
    return `ws://${trimmed.slice("http://".length)}/api/ws`;
  }
  return `${trimmed}/api/ws`;
}

function endpointUrl(
  baseUrl: string,
  segments: ReadonlyArray<string>,
  query?: Record<string, string | number | boolean | undefined>,
): string {
  const base = baseUrl.trim().replace(/\/+$/, "");
  const path = segments.map((s) => encodeURIComponent(s)).join("/");
  const url = new URL(`${base}/${path}`);
  if (query) {
    for (const [k, v] of Object.entries(query)) {
      if (v !== undefined) {
        url.searchParams.set(k, String(v));
      }
    }
  }
  return url.toString();
}

function decodeWith<A, I>(
  schema: Schema.Schema<A, I, never>,
  raw: unknown,
): Effect.Effect<A, DecodeError> {
  return Schema.decodeUnknown(schema)(raw).pipe(
    Effect.mapError(
      (cause) =>
        new DecodeError({
          message: `Failed to decode RelayPod payload: ${cause.message}`,
          cause,
        }),
    ),
  );
}

export type FetchLike = typeof fetch;

export function makeWorkspaceApi(
  fetchImpl: FetchLike = globalThis.fetch.bind(globalThis),
): WorkspaceApiService {
  const requestJson = <A, I>(
    endpoint: WorkspaceEndpoint,
    method: string,
    segments: ReadonlyArray<string>,
    schema: Schema.Schema<A, I, never>,
    options?: {
      readonly body?: unknown;
      readonly query?: Record<string, string | number | boolean | undefined>;
    },
  ): Effect.Effect<A, WorkspaceApiError> =>
    Effect.gen(function* () {
      const url = endpointUrl(endpoint.url, segments, options?.query);
      const response = yield* Effect.tryPromise({
        try: () =>
          fetchImpl(url, {
            method,
            headers: {
              Authorization: `Bearer ${endpoint.token}`,
              ...(options?.body !== undefined
                ? { "Content-Type": "application/json" }
                : {}),
            },
            body:
              options?.body !== undefined
                ? JSON.stringify(options.body)
                : undefined,
          }),
        catch: (cause) =>
          new NetworkError({
            message:
              cause instanceof Error ? cause.message : "Network request failed",
            url,
            cause,
          }),
      });

      if (!response.ok) {
        const text = yield* Effect.tryPromise({
          try: () => response.text(),
          catch: () => "",
        }).pipe(Effect.orElseSucceed(() => ""));
        let message = text || response.statusText || `HTTP ${response.status}`;
        try {
          const parsed = JSON.parse(text) as { error?: string };
          if (typeof parsed.error === "string" && parsed.error.length > 0) {
            message = parsed.error;
          }
        } catch {
          // keep plain text
        }
        if (response.status === 401 || response.status === 403) {
          return yield* Effect.fail(
            new AuthError({ status: response.status, message }),
          );
        }
        return yield* Effect.fail(
          new ApiError({ status: response.status, message }),
        );
      }

      const json = yield* Effect.tryPromise({
        try: () => response.json() as Promise<unknown>,
        catch: (cause) =>
          new DecodeError({
            message: "Response was not valid JSON",
            cause,
          }),
      });

      return yield* decodeWith(schema, json);
    });

  const requestVoid = (
    endpoint: WorkspaceEndpoint,
    method: string,
    segments: ReadonlyArray<string>,
    options?: {
      readonly body?: unknown;
      readonly query?: Record<string, string | number | boolean | undefined>;
    },
  ): Effect.Effect<void, WorkspaceApiError> =>
    Effect.gen(function* () {
      const { body, query } = options ?? {};
      const url = endpointUrl(endpoint.url, segments, query);
      const response = yield* Effect.tryPromise({
        try: () =>
          fetchImpl(url, {
            method,
            headers: {
              Authorization: `Bearer ${endpoint.token}`,
              ...(body !== undefined
                ? { "Content-Type": "application/json" }
                : {}),
            },
            body: body !== undefined ? JSON.stringify(body) : undefined,
          }),
        catch: (cause) =>
          new NetworkError({
            message:
              cause instanceof Error ? cause.message : "Network request failed",
            url,
            cause,
          }),
      });

      if (!response.ok) {
        const text = yield* Effect.tryPromise({
          try: () => response.text(),
          catch: () => "",
        }).pipe(Effect.orElseSucceed(() => ""));
        let message = text || response.statusText || `HTTP ${response.status}`;
        try {
          const parsed = JSON.parse(text) as { error?: string };
          if (typeof parsed.error === "string" && parsed.error.length > 0) {
            message = parsed.error;
          }
        } catch {
          // keep plain text
        }
        if (response.status === 401 || response.status === 403) {
          return yield* Effect.fail(
            new AuthError({ status: response.status, message }),
          );
        }
        return yield* Effect.fail(
          new ApiError({ status: response.status, message }),
        );
      }
    });

  const singleWsConnection = (
    endpoint: WorkspaceEndpoint,
    onStatus?: (status: "connected" | "reconnecting") => void,
    onSender?: (
      send: ((payload: Record<string, unknown>) => boolean) | null,
    ) => void,
  ): Stream.Stream<WsEvent, WorkspaceApiError> =>
    Stream.async<WsEvent, WorkspaceApiError>((emit) => {
      // Browser/WebView WebSocket cannot set custom Authorization headers; RelayPod accepts
      // `Authorization: Bearer <token>` on native clients and `?token=<token>` or subprotocol
      // when needed. Using query parameter for WebView compatibility over loopback/TLS.
      const wsUrl = new URL(buildWsUrl(endpoint.url));
      wsUrl.searchParams.set("token", endpoint.token);

      const ws = new WebSocket(wsUrl.toString());
      let pingTimer: ReturnType<typeof setInterval> | null = null;

      const clearPing = () => {
        if (pingTimer !== null) {
          clearInterval(pingTimer);
          pingTimer = null;
        }
      };

      const sendJson = (payload: Record<string, unknown>): boolean => {
        if (ws.readyState !== WebSocket.OPEN) return false;
        ws.send(JSON.stringify(payload));
        return true;
      };

      ws.addEventListener("open", () => {
        onStatus?.("connected");
        onSender?.(sendJson);
        pingTimer = setInterval(() => {
          if (ws.readyState === WebSocket.OPEN) {
            ws.send(JSON.stringify({ type: "ping" }));
          }
        }, 10_000);
      });

      ws.addEventListener("message", (event) => {
        if (typeof event.data !== "string") return;
        try {
          const parsed: unknown = JSON.parse(event.data);
          const decoded = Schema.decodeUnknownSync(WsEventSchema)(parsed);
          void emit.single(decoded);
        } catch {
          // Ignore unknown/pong frames gracefully
        }
      });

      ws.addEventListener("error", () => {
        clearPing();
        onSender?.(null);
        onStatus?.("reconnecting");
        void emit.fail(
          new NetworkError({
            message: "WebSocket connection error",
            url: wsUrl.origin + wsUrl.pathname,
          }),
        );
      });

      ws.addEventListener("close", (ev) => {
        clearPing();
        onSender?.(null);
        onStatus?.("reconnecting");
        if (ev.code === 4001 || ev.code === 4003) {
          void emit.fail(
            new AuthError({
              status: 401,
              message: ev.reason || "WebSocket authentication failed",
            }),
          );
        } else {
          void emit.fail(
            new NetworkError({
              message: ev.reason || `WebSocket closed (${ev.code})`,
              url: wsUrl.origin + wsUrl.pathname,
            }),
          );
        }
      });

      return Effect.sync(() => {
        clearPing();
        onSender?.(null);
        if (
          ws.readyState === WebSocket.OPEN ||
          ws.readyState === WebSocket.CONNECTING
        ) {
          ws.close();
        }
      });
    });

  const ackUnread = (ep: WorkspaceEndpoint, unreadId: string) =>
    requestVoid(ep, "POST", ["api", "unread", unreadId, "ack"]);

  return {
    me: (ep) => requestJson(ep, "GET", ["api", "me"], IdentitySchema),
    getInstructions: (ep) =>
      requestJson(ep, "GET", ["api", "instructions"], ServerInstructionsSchema),
    listIdentities: (ep) =>
      requestJson(ep, "GET", ["api", "identities"], Schema.Array(IdentitySchema)),
    createIdentity: (ep, input) =>
      requestJson(ep, "POST", ["api", "identities"], CreatedIdentitySchema, {
        body: {
          handle: input.handle,
          kind: input.kind,
          owner_id: null,
          agent_config: input.agent_config ?? null,
        },
      }),
    updateIdentity: (ep, identityId, input) =>
      requestJson(
        ep,
        "PATCH",
        ["api", "identities", identityId],
        IdentitySchema,
        { body: input },
      ),
    deleteIdentity: (ep, identityId) =>
      requestVoid(ep, "DELETE", ["api", "identities", identityId]),
    regenerateIdentityToken: (ep, identityId) =>
      requestJson(
        ep,
        "POST",
        ["api", "identities", identityId, "token"],
        CreatedIdentitySchema,
      ),
    listChannels: (ep, includeArchived = false) =>
      requestJson(ep, "GET", ["api", "channels"], Schema.Array(ChannelSchema), {
        query: includeArchived ? { include_archived: true } : undefined,
      }),
    createChannel: (ep, input) =>
      requestJson(ep, "POST", ["api", "channels"], ChannelSchema, {
        body: { name: input.name, description: input.description ?? "" },
      }),
    updateChannel: (ep, channelId, input) =>
      requestJson(ep, "PATCH", ["api", "channels", channelId], ChannelSchema, {
        body: input,
      }),
    deleteChannel: (ep, channelId) =>
      requestVoid(ep, "DELETE", ["api", "channels", channelId]),
    listChannelMessages: (ep, channelId, limit = 50) =>
      requestJson(
        ep,
        "GET",
        ["api", "channels", channelId, "messages"],
        Schema.Array(MessageSchema),
        { query: { limit } },
      ),
    postMessage: (ep, channelId, input) =>
      requestJson(
        ep,
        "POST",
        ["api", "channels", channelId, "messages"],
        MessageSchema,
        {
          body: {
            body: input.body,
            parent_id: input.parent_id ?? null,
            ...(input.ack_unread_id
              ? { ack_unread_id: input.ack_unread_id }
              : {}),
          },
        },
      ),
    deleteMessage: (ep, messageId, expectedReplyCount) =>
      requestVoid(ep, "DELETE", ["api", "messages", messageId], {
        query: { expected_reply_count: expectedReplyCount },
      }),
    getThread: (ep, messageId) =>
      requestJson(ep, "GET", ["api", "messages", messageId, "thread"], ThreadViewSchema),
    unackMessage: (ep, messageId) =>
      requestVoid(ep, "POST", ["api", "messages", messageId, "unack"]),
    searchMessages: (ep, input) =>
      requestJson(ep, "GET", ["api", "search"], Schema.Array(SearchHitSchema), {
        query: {
          q: input.query,
          channel: input.channel,
          author: input.author,
          include_archived: input.include_archived,
          limit: input.limit,
        },
      }),
    listUnread: (ep) =>
      requestJson(ep, "GET", ["api", "unread"], Schema.Array(UnreadItemSchema)),
    ackUnread,
    ackUnreadBatch: (ep, unreadIds) =>
      Effect.forEach(unreadIds, (id) => Effect.either(ackUnread(ep, id)), {
        concurrency: 4,
      }).pipe(
        Effect.map((results) =>
          results.flatMap((result) => {
            if (Either.isRight(result)) return [];
            const error = result.left;
            // The item may have been acknowledged or deleted since the click.
            return error._tag === "ApiError" && error.status === 404
              ? []
              : [error];
          }),
        ),
      ),
    resolveApproval: (ep, requestId, decision) =>
      requestVoid(ep, "POST", ["api", "approvals", requestId, "resolve"], {
        body: { decision },
      }),
    streamEvents: (ep, options) =>
      singleWsConnection(ep, options?.onStatus, options?.onSender).pipe(
        Stream.retry(
          Schedule.exponential("1 second").pipe(
            Schedule.union(Schedule.spaced("5 seconds")),
            Schedule.whileInput((err: WorkspaceApiError) => err._tag !== "AuthError"),
          ),
        ),
      ),
  };
}

export const WorkspaceApiLive: Layer.Layer<WorkspaceApi> = Layer.succeed(
  WorkspaceApi,
  makeWorkspaceApi(),
);
