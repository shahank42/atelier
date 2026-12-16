// A fake Convex for cloud tests: answers the node's mutations and keeps the node's online state.
// Like the real one, register needs a user sign-in and every other call needs the current node secret.
export const nodeId = "node-1"
// The signing secret of registration n. Convex hands it out on every nodes:register.
export const secretOf = (registration: number) => `secret-${registration}`

export class FakeConvex {
  registrations = 0
  beats = 0
  online = false
  notes: string[] = []
  // Registrations up to this one are refused, as if the node had been removed in the cloud.
  private revoked = 0
  readonly server = Bun.serve({
    port: 0,
    hostname: "127.0.0.1",
    fetch: async (req) => {
      const { path, args } = (await req.json()) as { path: string; args: Record<string, unknown> }
      const signedIn = req.headers.has("authorization")
      const asNode = !signedIn && args["nodeId"] === nodeId && args["nodeSecret"] === secretOf(this.registrations) &&
        this.registrations > this.revoked
      if (path === "nodes:register" ? !signedIn : !asNode) {
        // The shape production Convex sends for a ConvexError: the reason is only in errorData.
        const reason = path === "nodes:register" ? "Sign in first" : "Computer not recognized"
        return Response.json({ status: "error", errorMessage: "Server Error", errorData: reason })
      }
      const value = (() => {
        switch (path) {
          case "nodes:register":
            this.registrations += 1
            this.online = true
            return { nodeId, signingSecret: secretOf(this.registrations) }
          case "nodes:heartbeat":
            this.beats += 1
            this.online = true
            return null
          case "nodes:setOffline":
            this.online = false
            return null
          case "notifications:send":
            this.notes.push(String(args["title"]))
            return null
          default:
            throw new Error(`unexpected mutation ${path}`)
        }
      })()
      return Response.json({ status: "success", value })
    }
  })

  revoke() {
    this.revoked = this.registrations
    this.online = false
  }

  get url() {
    return `http://127.0.0.1:${this.server.port}`
  }

  // Bounded poll: the heartbeat fiber sends its first beat right after registering.
  async waitBeats(n: number) {
    for (let i = 0; i < 400 && this.beats < n; i++) await Bun.sleep(5)
    return this.beats >= n
  }
}
