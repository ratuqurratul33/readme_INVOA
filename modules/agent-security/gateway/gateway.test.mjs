import test from "node:test";
import assert from "node:assert/strict";
import { Miniflare, convertV4MiniflareOptions } from "miniflare";
import {readFileSync} from "node:fs";
import {parseEnv} from "node:util";

const key = "synthetic".repeat(5);
const settings = { PROVIDER:"openai", ENABLED:"true", GATEWAY_KEY:key, OPENAI_API_KEY:"test-provider",
  OPENAI_MODEL:"gpt-5.4-mini", RPM:"10", DAILY:"100" };
const payload = {
  model:"invoa-team", stream:false, tool_choice:"auto", parallel_tool_calls:false,
  messages:[{role:"system",content:"Pilih satu tool sesuai maksud. Panggil dengan {}."},
    {role:"user",content:"Simulasi HPP menu dengan harga jual [NOMINAL_1]"}],
  tools:["simulate_hpp_food_cost","prepare_expense_draft"].map(name =>
    ({type:"function",function:{name,parameters:{type:"object",properties:{},additionalProperties:false}}}))
};
const url = "http://localhost/v1/chat/completions";
function setup(t, vars={}, upstream) {
  const worker = new Miniflare(convertV4MiniflareOptions({
    modules:true, scriptPath:"gateway.mjs", compatibilityDate:"2026-06-01",
    bindings:{...settings,...vars},durableObjects:{LIMITS:{className:"Budget",useSQLite:true}},
    ...(upstream ? {outboundService:upstream} : {})
  }));
  t.after(()=>worker.dispose());
  return (body=payload, token=key) => worker.dispatchFetch(url,{
    method:"POST",headers:{"Content-Type":"application/json",Authorization:"Bearer "+token},
    body:JSON.stringify(body)
  });
}
const ok = () => Response.json({choices:[{message:{role:"assistant",content:"OK"}}]});
test("allow only backend requests, bound payload and pin upstream",async t=>{
  let calls=0, received;
  const post=setup(t,{},async req=>{
    calls++;
    received=[req.url,req.headers.get("Authorization"),await req.json()];
    return ok();
  });
  assert.equal((await post(payload,"wrong")).status,401);
  assert.equal((await post({...payload,model:"frontier"})).status,400);
  assert.equal((await post({...payload,tools:[]})).status,400);
  assert.equal((await post({...payload,messages:[]})).status,400);
  assert.equal((await post({...payload,pad:"a".repeat(33000)})).status,413);
  const r=await post({...payload,extra:"ignored"});
  assert.equal(r.status,200);
  assert.equal((await r.json()).choices[0].message.content,"OK");
  assert.equal(calls,1);
  assert.deepEqual(received,["https://api.openai.com/v1/chat/completions","Bearer test-provider",
    {...payload,model:settings.OPENAI_MODEL,store:false,max_completion_tokens:512}]);
});
for(const limit of ["RPM","DAILY"])test(limit+" is atomic",async t=>{
  const post=setup(t,{[limit]:"2"},ok);
  const statuses=await Promise.all(Array.from({length:5},async()=> (await post()).status));
  assert.deepEqual(statuses.sort(),[200,200,429,429,429]);
});
test("disabled by configuration",async t=>{
  assert.equal((await setup(t,{ENABLED:"false"},ok)()).status,503);
});
test("provider error stays private",async t=>{
  const r=await setup(t,{},()=>new Response("private",{status:401}))();
  assert.equal(r.status,502);
  assert.deepEqual(await r.json(),{error:"gateway_unavailable"});
});
test("official OpenAI tool call",{skip:process.env.LIVE_OPENAI!=="1"},async t=>{
  const {OPENAI_API_KEY}=parseEnv(readFileSync(".dev.vars","utf8"));
  assert.ok(OPENAI_API_KEY);
  const r=await setup(t,{OPENAI_API_KEY})();
  assert.equal(r.status,200);
  assert.equal((await r.json()).choices[0].message.tool_calls[0].function.name,"simulate_hpp_food_cost");
});

const router = { PROVIDER:"9router", NINE_ROUTER_BASE:"https://router.test", NINE_ROUTER_KEY:"router-test" };
test("9Router pins Frontier and ignores caller routing",async t=>{
  let dest;
  const post=setup(t,router,async req=>{
    const body=await req.json();
    dest=[req.url,req.headers.get("authorization"),body.model,body.provider];
    return ok();
  });
  assert.equal((await post({...payload,provider:"openai",url:"https://example.test"})).status,200);
  assert.deepEqual(dest,["https://router.test/v1/chat/completions","Bearer router-test","frontier",undefined]);
});
test("invalid router configuration never falls back to paid API",async t=>{
  const post=setup(t,{...router,NINE_ROUTER_BASE:"http://router.test"},ok);
  assert.equal((await post()).status,503);
});
test("local Frontier via Worker",{skip:process.env.LIVE_FRONTIER!=="1"},async t=>{
  const local=parseEnv(readFileSync("../../../backend/.env","utf8"));
  const base=new URL(local.AGENT_LLM_BASE_URL);
  assert.equal(base.hostname,"127.0.0.1");
  assert.equal(local.AGENT_LLM_MODEL,"frontier");
  const post=setup(t,router,async req=>{
    const res=await fetch(local.AGENT_LLM_BASE_URL.replace(/[/]$/,"")+"/chat/completions",{
      method:"POST",redirect:"error",signal:AbortSignal.timeout(20000),
      headers:{"Content-Type":"application/json",Authorization:"Bearer "+local.AGENT_LLM_API_KEY},
      body:await req.text()
    });
    return new Response(await res.text(),{status:res.status});
  });
  for(const [prompt,name] of [["Simulasi HPP menu jika harga jual [NOMINAL_1]","simulate_hpp_food_cost"],
    ["Catat biaya listrik [NOMINAL_1] dari [KAS_1]","prepare_expense_draft"]]){
    const start=Date.now();
    const r=await post({...payload,messages:[payload.messages[0],{role:"user",content:prompt}]});
    assert.equal(r.status,200);
    assert.equal((await r.json()).choices[0].message.tool_calls[0].function.name,name);
    console.log(name,Date.now()-start,"ms");
  }
});
test("temporary tunnel fails closed without a valid deadline", async t=>{
  const post=setup(t,{...router,NINE_ROUTER_BASE:"https://temporary.trycloudflare.com",TUNNEL_UNTIL:"1"},ok);
  assert.equal((await post()).status,503);
});
test("pool mode fails over from unavailable 9router to free Groq/Gemini without paid OpenAI", async t=>{
  const seen=[];
  const post=setup(t,{
    PROVIDER:"pool",
    NINE_ROUTER_BASE:"https://router.test",
    NINE_ROUTER_KEY:"router-test",
    GROQ_API_KEY:"groq-test",
    GEMINI_API_KEY:"gemini-test",
    OPENAI_API_KEY:"paid-never-used",
  },async req=>{
    const b=await req.json();
    seen.push([req.url,b.model]);
    if(req.url.startsWith("https://router.test")) return new Response("down",{status:502});
    if(req.url.includes("api.groq.com")) return ok();
    return new Response("unexpected",{status:500});
  });
  const r=await post();
  assert.equal(r.status,200);
  assert.equal(seen[0][0],"https://router.test/v1/chat/completions");
  assert.equal(seen[0][1],"frontier");
  assert.ok(seen.some(([u])=>u.includes("api.groq.com")));
  assert.ok(seen.every(([u])=>!u.includes("api.openai.com")));
});
test("pool mode returns 503 when no free or router secrets exist (never uses OpenAI)", async t=>{
  const post=setup(t,{PROVIDER:"pool",OPENAI_API_KEY:"paid-never-used"},ok);
  assert.equal((await post()).status,503);
});
test("slow pool shares one 16s deadline across attempts", async t=>{
  let calls=0;
  const post=setup(t,{PROVIDER:"pool",GROQ_API_KEY:"test",GEMINI_API_KEY:"test"},async ()=>{
    calls++;
    await new Promise(resolve=>setTimeout(resolve, 5600));
    return new Response("down",{status:503});
  });
  const start=Date.now();
  const r=await post();
  assert.equal(r.status,504);
  assert.equal(calls,3);
  assert.ok(Date.now()-start < 20000);
});
