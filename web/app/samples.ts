export interface SandboxSample {
  id: string;
  label: string;
  badge: string;
  filename: string;
  summary: string;
  payload: string;
}

export const SANDBOX_SAMPLES: SandboxSample[] = [
  {
    id: "claude-cache-miss",
    label: "Runaway Cache-Miss Session",
    badge: "Claude Code JSONL",
    filename: "claude-cache-miss.jsonl",
    summary: "3 turns with zero prompt-cache reads, inflating context tokens and a 1.8s Bash approval wait.",
    payload: [
      JSON.stringify({
        type: "user",
        uuid: "u-cm-1",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:00.000Z",
        message: { role: "user", content: "Audit checkout retries and trace errors." },
      }),
      JSON.stringify({
        type: "assistant",
        uuid: "a-cm-1",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:02.100Z",
        durationMs: 2100,
        message: {
          role: "assistant",
          model: "claude-sonnet-4-5",
          usage: {
            input_tokens: 4200,
            output_tokens: 340,
            cache_read_input_tokens: 0,
            cache_creation_input_tokens: 0,
          },
          content: [
            {
              type: "tool_use",
              id: "tu-cm-1",
              name: "Read",
              input: { file_path: "src/checkout.rs" },
            },
          ],
        },
      }),
      JSON.stringify({
        type: "user",
        uuid: "u-cm-2",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:02.600Z",
        message: {
          role: "user",
          content: [{ type: "tool_result", tool_use_id: "tu-cm-1", content: "ok" }],
        },
      }),
      JSON.stringify({
        type: "user",
        uuid: "u-cm-3",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:05.000Z",
        message: { role: "user", content: "Now run the full integration suite with verbose traces." },
      }),
      JSON.stringify({
        type: "assistant",
        uuid: "a-cm-2",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:08.400Z",
        durationMs: 3400,
        message: {
          role: "assistant",
          model: "claude-sonnet-4-5",
          usage: {
            input_tokens: 11800,
            output_tokens: 520,
            cache_read_input_tokens: 0,
            cache_creation_input_tokens: 0,
          },
          content: [
            {
              type: "tool_use",
              id: "tu-cm-2",
              name: "Bash",
              input: { command: "cargo test --workspace" },
            },
          ],
        },
      }),
      JSON.stringify({
        type: "user",
        uuid: "u-cm-4",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:10.200Z",
        message: {
          role: "user",
          content: [{ type: "tool_result", tool_use_id: "tu-cm-2", content: "passed" }],
        },
      }),
      JSON.stringify({
        type: "user",
        uuid: "u-cm-5",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:12.000Z",
        message: { role: "user", content: "Summarize the failing dependency and patch it." },
      }),
      JSON.stringify({
        type: "assistant",
        uuid: "a-cm-3",
        sessionId: "cc-cache-miss-demo",
        timestamp: "2026-12-09T14:00:17.200Z",
        durationMs: 5200,
        message: {
          role: "assistant",
          model: "claude-sonnet-4-5",
          usage: {
            input_tokens: 24600,
            output_tokens: 890,
            cache_read_input_tokens: 0,
            cache_creation_input_tokens: 0,
          },
          content: [{ type: "text", text: "Root cause isolated in email retry timeout." }],
        },
      }),
    ].join("\n"),
  },
  {
    id: "codex-retry-storm",
    label: "Tool Retry Storm",
    badge: "Codex Rollout JSONL",
    filename: "rollout-retry-storm.jsonl",
    summary: "Codex session hitting repeated failing cargo runs before switching arguments and recovering.",
    payload: [
      JSON.stringify({
        timestamp: "2026-12-09T14:10:00.000Z",
        type: "session_meta",
        payload: { id: "codex-retry-storm", model: "gpt-5.3-codex" },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:00.200Z",
        type: "event_msg",
        payload: { type: "user_message", message: "Run the SVG golden suite and fix the failing theme assertion." },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:01.000Z",
        type: "response_item",
        payload: {
          type: "function_call",
          name: "exec_command",
          call_id: "call_retry_1",
          arguments: "{\"cmd\":\"cargo test --test golden_tests\"}",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:02.900Z",
        type: "response_item",
        payload: {
          type: "function_call_output",
          call_id: "call_retry_1",
          output: "Process exited with code 101\nerror: test failed",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:03.400Z",
        type: "response_item",
        payload: {
          type: "function_call",
          name: "exec_command",
          call_id: "call_retry_2",
          arguments: "{\"cmd\":\"cargo test --test golden_tests\"}",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:05.100Z",
        type: "response_item",
        payload: {
          type: "function_call_output",
          call_id: "call_retry_2",
          output: "Process exited with code 101\nerror: test failed",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:05.500Z",
        type: "response_item",
        payload: {
          type: "function_call",
          name: "exec_command",
          call_id: "call_retry_2b",
          arguments: "{\"cmd\":\"cargo test --test golden_tests\"}",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:06.100Z",
        type: "response_item",
        payload: {
          type: "function_call_output",
          call_id: "call_retry_2b",
          output: "Process exited with code 101\nerror: test failed",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:06.800Z",
        type: "event_msg",
        payload: {
          type: "token_count",
          info: { last_token_usage: { input_tokens: 5800, cached_input_tokens: 1400, output_tokens: 460 } },
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:07.600Z",
        type: "event_msg",
        payload: { type: "user_message", message: "Scope the test run to telorama-svg with --locked." },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:08.400Z",
        type: "response_item",
        payload: {
          type: "function_call",
          name: "exec_command",
          call_id: "call_retry_3",
          arguments: "{\"cmd\":\"cargo test --locked -p telorama-svg --test golden_tests\"}",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:10.000Z",
        type: "response_item",
        payload: {
          type: "function_call_output",
          call_id: "call_retry_3",
          output: "Process exited with code 0\ntest result: ok. 60 passed",
        },
      }),
      JSON.stringify({
        timestamp: "2026-12-09T14:10:10.800Z",
        type: "event_msg",
        payload: {
          type: "token_count",
          info: { last_token_usage: { input_tokens: 7900, cached_input_tokens: 4800, output_tokens: 390 } },
        },
      }),
    ].join("\n"),
  },
  {
    id: "otel-n-plus-one",
    label: "N+1 Checkout Outage",
    badge: "OTLP Trace JSON",
    filename: "n-plus-one-checkout.json",
    summary: "Distributed trace with 4 sequential inventory fan-out calls and a 100% failing email downstream.",
    payload: JSON.stringify(
      {
        resourceSpans: [
          {
            resource: {
              attributes: [{ key: "service.name", value: { stringValue: "frontend" } }],
            },
            scopeSpans: [
              {
                scope: { name: "telorama-sandbox" },
                spans: [
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000001",
                    name: "POST /checkout",
                    kind: 2,
                    startTimeUnixNano: "1794840000000000000",
                    endTimeUnixNano: "1794840000620000000",
                    status: { code: 1 },
                  },
                ],
              },
            ],
          },
          {
            resource: {
              attributes: [{ key: "service.name", value: { stringValue: "checkout" } }],
            },
            scopeSpans: [
              {
                scope: { name: "telorama-sandbox" },
                spans: [
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000002",
                    parentSpanId: "1000000000000001",
                    name: "Checkout.PlaceOrder",
                    kind: 2,
                    startTimeUnixNano: "1794840000010000000",
                    endTimeUnixNano: "1794840000605000000",
                    status: { code: 1 },
                  },
                ],
              },
            ],
          },
          {
            resource: {
              attributes: [{ key: "service.name", value: { stringValue: "inventory" } }],
            },
            scopeSpans: [
              {
                scope: { name: "telorama-sandbox" },
                spans: [
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000003",
                    parentSpanId: "1000000000000002",
                    name: "Inventory.ReserveItem",
                    kind: 2,
                    startTimeUnixNano: "1794840000020000000",
                    endTimeUnixNano: "1794840000095000000",
                    status: { code: 1 },
                  },
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000004",
                    parentSpanId: "1000000000000002",
                    name: "Inventory.ReserveItem",
                    kind: 2,
                    startTimeUnixNano: "1794840000100000000",
                    endTimeUnixNano: "1794840000185000000",
                    status: { code: 1 },
                  },
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000005",
                    parentSpanId: "1000000000000002",
                    name: "Inventory.ReserveItem",
                    kind: 2,
                    startTimeUnixNano: "1794840000190000000",
                    endTimeUnixNano: "1794840000270000000",
                    status: { code: 1 },
                  },
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000006",
                    parentSpanId: "1000000000000002",
                    name: "Inventory.ReserveItem",
                    kind: 2,
                    startTimeUnixNano: "1794840000275000000",
                    endTimeUnixNano: "1794840000360000000",
                    status: { code: 1 },
                  },
                ],
              },
            ],
          },
          {
            resource: {
              attributes: [{ key: "service.name", value: { stringValue: "payment" } }],
            },
            scopeSpans: [
              {
                scope: { name: "telorama-sandbox" },
                spans: [
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000007",
                    parentSpanId: "1000000000000002",
                    name: "Payment.Authorize",
                    kind: 2,
                    startTimeUnixNano: "1794840000365000000",
                    endTimeUnixNano: "1794840000555000000",
                    status: { code: 1 },
                  },
                ],
              },
            ],
          },
          {
            resource: {
              attributes: [{ key: "service.name", value: { stringValue: "email" } }],
            },
            scopeSpans: [
              {
                scope: { name: "telorama-sandbox" },
                spans: [
                  {
                    traceId: "9f8e7d6c5b4a39281726354433221100",
                    spanId: "1000000000000008",
                    parentSpanId: "1000000000000002",
                    name: "Email.SendReceipt",
                    kind: 2,
                    startTimeUnixNano: "1794840000560000000",
                    endTimeUnixNano: "1794840000595000000",
                    status: { code: 2, message: "smtp connection reset" },
                  },
                ],
              },
            ],
          },
        ],
      },
      null,
      2
    ),
  },
];
