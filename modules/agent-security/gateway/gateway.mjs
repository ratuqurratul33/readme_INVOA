import { DurableObject } from "cloudflare:workers";

// A single durable counter for the team, including concurrent requests across regions.
export class Budget extends DurableObject {
  async reserve(minuteLimit, dayLimit) {
    const minute = Math.floor(Date.now() / 60000);
    const day = Math.floor(minute / 1440);
    return this.ctx.storage.transaction(async tx => {
      const last = await tx.get("usage");
      const recent = last?.minute === minute ? last.recent : 0;
      const today = last?.day === day ? last.today : 0;
      if (recent >= minuteLimit || today >= dayLimit) return false;
      await tx.put("usage", { minute, day, recent: recent + 1, today: today + 1 });
      return true;
    });
  }
}

// Only deployment settings select the provider. Never follow a client URL or redirect.
const cooldown = new Map();
let primaryCursor = 0;
let secondaryCursor = 0;

function poolCandidates(env) {
  const routes = [];
  if (env.NINE_ROUTER_BASE && env.NINE_ROUTER_KEY) {
    const base = URL.canParse(env.NINE_ROUTER_BASE) && new URL(env.NINE_ROUTER_BASE);
    const okTunnel =
      !base?.hostname?.endsWith(".trycloudflare.com") ||
      Number(env.TUNNEL_UNTIL) > Date.now();
    if (base && base.protocol === "https:" && base.origin === env.NINE_ROUTER_BASE && okTunnel) {
      routes.push({
        id: "9router/frontier",
        endpoint: base.origin + "/v1/chat/completions",
        key: env.NINE_ROUTER_KEY,
        options: { model: "frontier", max_tokens: 512 },
        timeoutMs: 7000,
      });
    }
  }
  const groups = [];
  if (env.GROQ_API_KEY?.trim()) {
    groups.push(
      ["openai/gpt-oss-120b", "qwen/qwen3.8-27b", "openai/gpt-oss-20b"].map((model) => ({
        id: "groq/" + model,
        endpoint: "https://api.groq.com/openai/v1/chat/completions",
        key: env.GROQ_API_KEY.trim(),
        options: { model, max_tokens: 512 },
        timeoutMs: 8000,
      })),
    );
  }
  if (env.GEMINI_API_KEY?.trim()) {
    groups.push(
      ["gemini-3-flash-preview", "gemini-3.5-flash-lite", "gemini-3.1-flash-lite"].map((model) => ({
        id: "gemini/" + model,
        endpoint: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        key: env.GEMINI_API_KEY.trim(),
        options: { model, max_tokens: 512 },
        timeoutMs: 10000,
      })),
    );
  }
  const secondary = [];
  if (env.OPENROUTER_API_KEY?.trim()) {
    secondary.push(
      [
        "google/gemma-4-26b-a4b-it:free",
        "nvidia/nemotron-3.5-lightning:free",
        "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning:free",
      ].map((model) => ({
        id: "openrouter/" + model,
        endpoint: "https://openrouter.ai/api/v1/chat/completions",
        key: env.OPENROUTER_API_KEY.trim(),
        options: { model, max_tokens: 512 },
        timeoutMs: 10000,
      })),
    );
  }
  if (env.NVIDIA_API_KEY?.trim()) {
    secondary.push(
      ["nvidia/nemotron-3.5-lightning-30b-a3b"].map((model) => ({
        id: "nvidia/" + model,
        endpoint: "https://integrate.api.nvidia.com/v1/chat/completions",
        key: env.NVIDIA_API_KEY.trim(),
        options: { model, max_tokens: 512 },
        timeoutMs: 10000,
      })),
    );
  }
  if (env.OLLAMA_API_KEY?.trim()) {
    secondary.push(
      ["glm-5.3-flash", "mimo-v2.6-flash"].map((model) => ({
        id: "ollama/" + model,
        endpoint: "https://ollama.com/v1/chat/completions",
        key: env.OLLAMA_API_KEY.trim(),
        options: { model, max_tokens: 512 },
        timeoutMs: 10000,
      })),
    );
  }
  if (env.OPENCODE_API_KEY?.trim()) {
    secondary.push(
      ["deepseek-v4.1-flash-free", "mimo-v2.6-flash-free"].map((model) => ({
        id: "opencode/" + model,
        endpoint: "https://opencode.ai/zen/v1/chat/completions",
        key: env.OPENCODE_API_KEY.trim(),
        options: { model, max_tokens: 512 },
        timeoutMs: 10000,
      })),
    );
  }
  const interleave = (gs) => {
    const out = [];
    const maxLen = Math.max(0, ...gs.map((g) => g.length));
    for (let i = 0; i < maxLen; i++) for (const g of gs) if (g[i]) out.push(g[i]);
    return out;
  };
  const primaryList = interleave(groups);
  const secondaryList = interleave(secondary);
  const now = Date.now();
  const rotatePrimary = (list) => {
    if (!list.length) return [];
    const start = primaryCursor % list.length;
    primaryCursor = (primaryCursor + 1) % list.length;
    const rotated = [...list.slice(start), ...list.slice(0, start)];
    const ready = rotated.filter((c) => (cooldown.get(c.id) ?? 0) <= now);
    return ready.length ? ready : rotated;
  };
  const rotateSecondary = (list) => {
    if (!list.length) return [];
    const start = secondaryCursor % list.length;
    secondaryCursor = (secondaryCursor + 1) % list.length;
    const rotated = [...list.slice(start), ...list.slice(0, start)];
    const ready = rotated.filter((c) => (cooldown.get(c.id) ?? 0) <= now);
    return ready.length ? ready : rotated;
  };
  routes.push(...[...rotatePrimary(primaryList), ...rotateSecondary(secondaryList)].slice(0, 5));
  return routes;
}

function provider(env) {
  if (env.PROVIDER === "pool") {
    const list = poolCandidates(env);
    return list.length ? list : null;
  }
  if (env.PROVIDER === "9router" && env.NINE_ROUTER_BASE && env.NINE_ROUTER_KEY) {
    const base = URL.canParse(env.NINE_ROUTER_BASE) && new URL(env.NINE_ROUTER_BASE);
    if (!base || base.protocol !== "https:" || base.origin !== env.NINE_ROUTER_BASE) return null;
    if (base.hostname.endsWith(".trycloudflare.com") &&
        !(Number(env.TUNNEL_UNTIL) > Date.now())) return null;
    return [{ id: "9router/frontier", endpoint: base.origin + "/v1/chat/completions", key: env.NINE_ROUTER_KEY,
      options: {model:"frontier", max_tokens:512}, timeoutMs: 16000 }];
  }
  if (env.PROVIDER === "openai" && env.OPENAI_API_KEY && env.OPENAI_MODEL) {
    return [{ id: "openai/" + env.OPENAI_MODEL, endpoint:"https://api.openai.com/v1/chat/completions", key:env.OPENAI_API_KEY,
      options:{model:env.OPENAI_MODEL, store:false, max_completion_tokens:512}, timeoutMs: 16000 }];
  }
  return null;
}
const reply = (status, data = {error: "gateway_unavailable"}) =>
  Response.json(data, { status, headers: {"Cache-Control":"no-store"} });

function authenticated(request, key) {
  if (!key || key.length < 32) return false;
  const enc = new TextEncoder();
  const actual = enc.encode(request.headers.get("authorization") || "");
  const expected = enc.encode("Bearer " + key);
  return actual.length === expected.length && crypto.subtle.timingSafeEqual(actual, expected);
}

const pairs = [
  ["prepare_purchase_draft","read_ingredients_stock"],
  ["simulate_hpp_food_cost","prepare_expense_draft"],
];

function valid(body) {
  const {model, messages, tools, stream, tool_choice, parallel_tool_calls} = body ?? {};
  if (model !== "invoa-team" || stream !== false || tool_choice !== "auto" ||
      parallel_tool_calls !== false || !Array.isArray(messages) || messages.length > 32 ||
      messages[0]?.role !== "system" || messages.at(-1)?.role !== "user" ||
      !Array.isArray(tools) || tools.length !== 2) return false;
  const pair = pairs.find(names => names.every((name,i) =>
    tools[i]?.type === "function" && tools[i].function?.name === name &&
    tools[i].function.parameters?.type === "object"));
  if (!pair) return false;
  return messages.every((m,i) => {
    if (!m || (i && !["assistant","user","tool"].includes(m.role))) return false;
    if (m.tool_calls !== undefined) {
      return m.role === "assistant" && Array.isArray(m.tool_calls) && m.tool_calls.length === 1 &&
        pair.includes(m.tool_calls[0]?.function?.name) && m.content === null;
    }
    return typeof m.content === "string" && m.content.length <= 6000;
  });
}

// Leave 4 seconds for transport under the backend's default 20s timeout.
const REQUEST_MS = 16000;
async function handle(req, env, deadline) {
  if (new URL(req.url).pathname !== "/v1/chat/completions") return reply(404);
  if (req.method !== "POST") return reply(405);
  if (!authenticated(req,env.GATEWAY_KEY)) return reply(401);
  const limits = [Number(env.RPM), Number(env.DAILY)];
  const target = provider(env);
  if (env.ENABLED !== "true" || !target ||
      !limits.every(n => Number.isSafeInteger(n) && n > 0)) return reply(503);
  if (req.headers.get("content-type")?.split(";")[0] !== "application/json") return reply(415);
  if (!req.body || Number(req.headers.get("content-length")) > 32768) return reply(413);
  let body;
  try {
    const bytes = new Uint8Array(32768);
    let size = 0;
    for await (const chunk of req.body) {
      if (size + chunk.length > bytes.length) return reply(413);
      bytes.set(chunk,size);
      size += chunk.length;
    }
    body = JSON.parse(new TextDecoder().decode(bytes.subarray(0,size)));
  } catch { return reply(400); }
  if (!valid(body)) return reply(400);
  if (deadline.aborted) return reply(504);
  if (!await env.LIMITS.getByName("team").reserve(...limits)) return reply(429);
  let lastStatus = 502;
  for (const candidate of target) {
    if (deadline.aborted) return reply(504);
    try {
      const response = await fetch(candidate.endpoint, {
        method:"POST", redirect:"manual",
        signal:AbortSignal.any([deadline, AbortSignal.timeout(candidate.timeoutMs ?? REQUEST_MS)]),
        headers:{"Authorization":"Bearer " + candidate.key,"Content-Type":"application/json"},
        body:JSON.stringify({
          ...candidate.options, messages:body.messages, tools:body.tools,
          stream:false, tool_choice:"auto", parallel_tool_calls:false
        })
      });
      if (!response.ok) {
        await response.body?.cancel();
        lastStatus = response.status === 429 ? 429 : 502;
        cooldown.set(candidate.id, Date.now() + (response.status === 429 ? 90000 : 30000));
        continue;
      }
      const message = (await response.json())?.choices?.[0]?.message;
      if (message?.role !== "assistant") {
        lastStatus = 502;
        cooldown.set(candidate.id, Date.now() + 30000);
        continue;
      }
      cooldown.delete(candidate.id);
      const {content, tool_calls} = message;
      return reply(200, {choices:[{message:{role:"assistant",content,tool_calls}}]});
    } catch {
      if (deadline.aborted) return reply(504);
      lastStatus = 502;
      cooldown.set(candidate.id, Date.now() + 30000);
    }
  }
  return reply(lastStatus);
}

export default {
  async fetch(request, env) {
    const controller = new AbortController();
    let timer;
    const timeout = new Promise(resolve => {
      timer = setTimeout(() => {
        controller.abort();
        resolve(reply(504));
      }, REQUEST_MS);
    });
    try { return await Promise.race([handle(request,env,controller.signal), timeout]); }
    catch { return reply(502); }
    finally { clearTimeout(timer); }
  }
};
