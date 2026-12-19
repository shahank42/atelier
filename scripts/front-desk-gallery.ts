import { Database } from "bun:sqlite"
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import type { SubagentStatus } from "../packages/protocol/src/ai.ts"

type Task = readonly [name: string, status: SubagentStatus, summary: string]
const meal: Task = ["Weekly meal plan", "working", "Checking ingredients"]
const shopping: Task = ["Grocery list", "done", "The grocery list is ready."]
const travel: Task = ["Train reservation", "needs_input", "Would you like the 9 AM train?"]
const states: Record<SubagentStatus, [string, string]> = {
  pending: ["Waiting", "Waiting to start"], working: ["Working", "Checking ingredients"],
  done: ["Done", "The plan is ready."], failed: ["Failed", "I couldn't check the prices."],
  blocked: ["Blocked", "Waiting for your schedule"], cancelled: ["Cancelled", "Cancelled"],
  needs_input: ["Needs your input", "Which days should I plan for?"], unknown: ["Outcome unknown", "Waiting for confirmation."]
}

// The normal desktop reads these snapshots over HTTP. Only the temporary E2E database is seeded.
export function captureFrontDesk(work: string, artifacts: string, room: string, desktop: (name: string, args: string[]) => void) {
  const db = new Database(join(work, "atelier.db"))
  db.run("PRAGMA busy_timeout = 5000")
  const dir = join(artifacts, "front-desk")
  mkdirSync(dir, { recursive: true })
  const cases: { id: string; expected: string[] }[] = ["both","first","done"].map(stage => ({id: "streaming-"+stage, expected:["Interleaved replies"]}))
  const seed = db.transaction((tasks: Task[], answer: string, quoted: boolean) => {
    db.run("UPDATE rooms SET pinned=(id=?)", [room])
    db.run("DELETE FROM decisions")
    db.run("DELETE FROM task_revisions")
    db.run("DELETE FROM subagents")
    db.run("DELETE FROM messages WHERE room_id=?", [room])
    const msg = db.prepare("INSERT INTO messages VALUES(?,?,?,?,?,?)")
    msg.run("original", room, "you", "Help me plan my week.", 1, "{}")
    const ids = tasks.map((_, i) => "t" + i)
    if (quoted) msg.run("other",room,"you","What about groceries?",2,"{}")
    if (answer) msg.run("answer", room, "front_desk", answer, 3, JSON.stringify({
      replyTo: "original", taskIds: ids.slice(0, 2)
    }))
    for (const [i, [name,status,summary]] of tasks.entries()) {
      db.run("INSERT INTO subagents(id,room_id,name,role,task,status,summary,created_at,updated_at,source_id) VALUES(?,?,?,?,?,?,?,?,?,?)",
        [ids[i]!,room,name,"Assistant",name,status,summary,100-i,100-i,"original"])
      if (tasks[i] === travel) db.run("INSERT INTO decisions(task_id,revision,question) VALUES(?,1,?)",[ids[i]!,summary])
    }
  })
  function shot(id: string, tasks: Task[], expected: string[], taps: string[] = [], answer = "I’ll get started.", quoted = false) {
    seed(tasks, answer, quoted)
    const base = join(dir,id)
    const events: object[] = ["room-0", ...taps].map((key,i) => ({ t: 0.1+i*0.4, type:"tap", key, wait_s:8 }))
    if (["swipe-reply","escape-reply","short-drag","left-drag","draft-quote","reply-all","remove-quote"].includes(id)) {
      const dx = id === "short-drag" ? 24 : id === "left-drag" ? -80 : 80
      events.push({t:0.3,type:"drag",dx,dy:1,dur:0.2,key:"msg-1",wait_s:8})
      if (id === "remove-quote") events.push({t:1.0,type:"tap",key:"clear-reply",wait_s:8})
      if (id === "escape-reply") events.push({t:0.9,type:"key",name:"Escape"})
    }
    if (id.startsWith("draft-")) {
      events.push({ t: 0.5+taps.length*0.4, focus_key: "composer", wait_s: 5 },
        { t: 0.7+taps.length*0.4, type:"type", text:"Make it vegetarian", every:0.01 })
    }
    writeFileSync(join(work,"capture.json"),JSON.stringify({events}))
    desktop(id, ["--script",join(work,"capture.json"),"--snap",base+".png","--tree",base+".json"])
    const raw = readFileSync(base+".json","utf8")
    const tree = JSON.parse(raw) as { warnings: unknown[] }
    if (tree.warnings.length || readFileSync(base+".png").length<1000) throw Error(id+" invalid capture "+JSON.stringify(tree.warnings))
    for (const text of expected) if (!raw.includes(text)) throw Error(id+" missing "+text)
    if (!quoted && raw.includes("quote-answer")) throw Error(id+" echoed the adjacent prompt")
    if (id.endsWith("-drag") && raw.includes("clear-reply")) throw Error(id+" selected a reply")
    if (id === "escape-reply" && raw.includes("clear-reply")) throw Error("Escape left the quote open")
    if (id === "needs_input-selected" && (raw.includes("Confirm-t0") || raw.includes("Decline-t0"))) throw Error("A freeform question offered approval")
    cases.push({id,expected})
    writeFileSync(join(dir,"index.html"),`<!doctype html><meta charset=utf-8><title>Front Desk checks</title>
<style>body{font:16px system-ui;background:#f7f6f1;color:#292722;margin:4%}main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(480px,100%),1fr));gap:24px}img{width:100%;border-radius:8px}a{color:inherit}</style>
<h1>Front Desk · ${cases.length} desktop captures</h1><p>Rune desktop with synthetic records on the local API. Open any image for full resolution.</p>
<main>${cases.map(({id: name,expected: checks})=>`<article><h3>${name.replaceAll("-"," ")}</h3><a href="${name}.png"><img src="${name}.png"></a><p>${checks.join(" · ")} · <a href="${name}.json">UI tree</a></p></article>`).join("")}</main>`)
  }
  try {
    shot("empty",[],["Nothing yet"],[],"")
    for (const status of Object.keys(states) as SubagentStatus[]) {
      const [label,reason] = states[status]
      const tasks: Task[] = [[meal[0],status,reason]]
      shot(status,tasks,[meal[0]])
      // Opening an agent shows its thread: "<room> · <status>" under its name.
      shot(status+"-selected",tasks,[meal[0],"Personal · "+label,"Back to the room"],["reference-answer-t0"])
    }
    shot("draft-text",[meal],["Make it vegetarian"])
    shot("draft-attached",[meal],["Make it vegetarian","Message this agent"],["subagent-t0"])
    shot("draft-target",[meal],["To Weekly meal plan","Message this agent"],["subagent-t0","agent-thread-back"])
    shot("draft-quote",[meal],["composer-context","Make it vegetarian"])
    shot("reference",[meal],["Started from your message"],["reference-answer-t0"])
    shot("reply-all",[meal,shopping],["composer-context"])
    shot("short-drag",[meal],["msg-1"])
    shot("left-drag",[meal],["msg-1"])
    shot("swipe-reply",[meal],["clear-reply"])
    shot("escape-reply",[meal],["msg-1"])
    shot("remove-quote",[meal],["msg-1"])
    shot("jump-to-original",[meal],["Show original"],["quote-answer"],"The plan is ready.",true)
    shot("decision",[travel],["Confirm","Decline"],["subagent-t0"])
    shot("declined",[travel],["Declined."],["subagent-t0","Decline-t0","agent-thread-back","msg-3"])
    shot("cancel",[meal],["Cancelled"],["subagent-t0","Cancel-t0","agent-thread-back","msg-3"])
    shot("status-read",[shopping],["The grocery list is ready."],["reference-answer-t0","send","agent-thread-back","msg-3"])
    shot("quoted-follow-up",[meal,shopping],["Show original","The total is ₹6,000."],[],"The total is ₹6,000.",true)
    shot("urgent",[travel],["Show original","The fare expires in ten minutes."],[],"The fare expires in ten minutes.",true)
    shot("attention",[travel,meal,shopping],[travel[0],"Working","Settled"])
    shot("widgets",[travel],["No widgets yet"],["right-panel-tabs-1"])
    const samples: [string, Task, string][] = [
      ["clarification",meal,"Which meal plan should I change?"],
      ["partial",meal,"The groceries cost ₹2,800. I’m still checking the plan."],
      ["unavailable",meal,"I couldn’t check the latest price."],
      ["expired",[travel[0],"failed","The fare expired."],"Ask for updated times before booking."],
      ["superseded",travel,"The time has changed. Please check the new offer."],
      ["confirmed",meal,"Confirmed. I’ll continue with that."],
      ["reconciled",[travel[0],"done","Booking confirmed"],"Your train is booked."],
      ["revised",meal,"I’ll update the plan to include vegetarian meals."],
      ["retrying",meal,"I’ll check again."],
      ["cycle",[meal[0],"blocked","Waiting for your schedule"],"These requests depend on each other."],
      ["cross-room",shopping,"I checked your calendar. Thursday is free."],
      ["old-quote",shopping,"I kept Fridays oat-free."],
      ["correction-limit",meal,"Could you clarify what you’d like me to do?"],
      ["failed-lookup",travel,"The provider couldn’t confirm the booking."],
      ["long-name",["Weekly meals and a shopping list for the entire family","done","Ready"],"Your plan is ready."]
    ]
    for (const [id,task,body] of samples) shot(id,[task],[body],[ ],body,true)
    const ten = Array.from({length:10},(_,i):Task=>["Plan "+(i+1),i<5?"failed":i<8?"needs_input":"done","Check details"])
    shot("ten-outcomes",ten,["Plan 1","Settled"])
    if (db.query("SELECT id FROM messages WHERE room_id=?").all(room).length!==2) throw Error("unexpected background messages")
    writeFileSync(join(dir,"manifest.json"),JSON.stringify(cases,null,2))
  } finally { db.close() }
}
