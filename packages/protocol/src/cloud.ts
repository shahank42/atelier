import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"

export class CloudForbidden extends Schema.TaggedError<CloudForbidden, { readonly brand: unique symbol }>()(
  "CloudForbidden",
  {},
  { httpApiStatus: 403 }
) {}

export class CloudLinkFailed extends Schema.TaggedError<CloudLinkFailed, { readonly brand: unique symbol }>()(
  "CloudLinkFailed",
  { message: Schema.String },
  { httpApiStatus: 502 }
) {}

export class CloudGroup extends HttpApiGroup.make("cloud")
  .add(
    HttpApiEndpoint.post("link", "/cloud/link", {
      payload: Schema.Struct({ cloudUrl: Schema.String, token: Schema.String, name: Schema.optional(Schema.String) }),
      success: Schema.Void,
      error: [CloudForbidden, CloudLinkFailed]
    })
  )
  .add(HttpApiEndpoint.post("unlink", "/cloud/unlink", { success: Schema.Void, error: CloudForbidden }))
{}
