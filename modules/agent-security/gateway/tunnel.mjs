import http from "node:http";
import {randomBytes, timingSafeEqual} from "node:crypto";
import {readFileSync} from "node:fs";
import {parseEnv} from "node:util";
import {spawn} from "node:child_process";
import {once} from "node:events";

const local=parseEnv(readFileSync("../../../backend/.env","utf8"));
if(local.AGENT_LLM_BASE_URL?.replace(/\/$/,"")!=="http://127.0.0.1:20128/v1" ||
   local.AGENT_LLM_MODEL!=="frontier" || !local.AGENT_LLM_API_KEY) throw Error("Check local Frontier configuration");

const key=randomBytes(32).toString("hex");
const expected=Buffer.from("Bearer "+key);
const path="/v1/chat/completions";
const server=http.createServer({requestTimeout:15000,headersTimeout:10000}, async(req,res)=>{
  const end=(status,body="{}")=>res.writeHead(status,{"Content-Type":"application/json","Cache-Control":"no-store"}).end(body);
  if(req.method!=="POST"||req.url!==path) return end(404);
  const token=Buffer.from(req.headers.authorization??"");
  if(token.length!==expected.length||!timingSafeEqual(token,expected))return end(401);
  try {
    const chunks=[];
    let size=0;
    for await(const chunk of req){
      size+=chunk.length;
      if(size>32768)return end(413);
      chunks.push(chunk);
    }
    const body=JSON.parse(Buffer.concat(chunks));
    if(body.model!=="frontier"||body.stream!==false||!Array.isArray(body.messages)||
       !Array.isArray(body.tools)||body.tools.length!==2)return end(400);
    const upstream=await fetch("http://127.0.0.1:20128"+path,{
      method:"POST",redirect:"error",signal:AbortSignal.timeout(14500),
      headers:{"Content-Type":"application/json",Authorization:"Bearer "+local.AGENT_LLM_API_KEY},
      body:JSON.stringify({model:"frontier",messages:body.messages,tools:body.tools,
        tool_choice:"auto",parallel_tool_calls:false,stream:false,max_tokens:512})
    });
    if(!upstream.ok)return end(502);
    const message=(await upstream.json())?.choices?.[0]?.message;
    if(message?.role!=="assistant")return end(502);
    end(200,JSON.stringify({choices:[{message:{role:"assistant",content:message.content,tool_calls:message.tool_calls}}]}));
  } catch {end(502)}
});
server.listen(0,"127.0.0.1");
await once(server,"listening");
const tunnel=spawn("cloudflared",["tunnel","--no-autoupdate","--protocol","http2","--url","http://127.0.0.1:"+server.address().port],{windowsHide:true,stdio:["ignore","ignore","pipe"]});
const stop=()=>{tunnel.kill();server.close();};
process.once("SIGINT",stop);
process.once("SIGTERM",stop);
tunnel.once("exit",()=>{server.close();console.log("Tunnel closed");});
const timer=setTimeout(stop,30*60*1000);
timer.unref();
let published=false;
tunnel.stderr.on("data",data=>{
  if(data.toString().includes("Registered tunnel connection")) console.log("Connected");
  if(data.toString().includes(" ERR ")) console.log("Connection error");
  const url=data.toString().match(/https:\/\/[a-z0-9-]+\.trycloudflare\.com\b/)?.[0];
  if(!url||published)return;
  published=true;
  console.log("Tunnel",url);
  const w=spawn(process.execPath,["node_modules/wrangler/bin/wrangler.js","secret","bulk"],{windowsHide:true,stdio:["pipe","ignore","ignore"],env:{...process.env,WRANGLER_SEND_METRICS:"false"}});
  w.stdin.on("error",()=>{});
  w.stdin.end(JSON.stringify({NINE_ROUTER_BASE:url,NINE_ROUTER_KEY:key}));
  w.on("exit",code=>{console.log("Worker configuration",code);if(code!==0)stop()});
});
