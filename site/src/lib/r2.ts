import { createHash, createHmac } from "node:crypto";

export interface R2Config {
  accountId: string;
  accessKeyId: string;
  secretAccessKey: string;
  bucketName: string;
  publicBaseUrl: string;
}

export function getR2ConfigFromEnv(): R2Config | null {
  const accountId = process.env.R2_ACCOUNT_ID?.trim() ?? "";
  const accessKeyId = process.env.R2_ACCESS_KEY_ID?.trim() ?? "";
  const secretAccessKey = process.env.R2_SECRET_ACCESS_KEY?.trim() ?? "";
  const bucketName = process.env.R2_BUCKET_NAME?.trim() ?? "";
  const publicBaseUrl = process.env.R2_PUBLIC_BASE_URL?.trim() ?? "";

  if (!accountId || !accessKeyId || !secretAccessKey || !bucketName) {
    return null;
  }

  return {
    accountId,
    accessKeyId,
    secretAccessKey,
    bucketName,
    publicBaseUrl: publicBaseUrl.replace(/\/+$/, ""),
  };
}

export function isR2Configured(): boolean {
  return getR2ConfigFromEnv() !== null;
}

export function getR2S3Endpoint(cfg: R2Config): string {
  return `https://${cfg.accountId}.r2.cloudflarestorage.com`;
}

export function getPublicModAssetUrl(objectKey: string): string {
  const cleanKey = objectKey.replace(/^\/+/, "");
  const cfg = getR2ConfigFromEnv();
  if (cfg?.publicBaseUrl) {
    return `${cfg.publicBaseUrl}/${cleanKey}`;
  }
  const envPublic = process.env.R2_PUBLIC_BASE_URL?.trim();
  if (envPublic) {
    return `${envPublic.replace(/\/+$/, "")}/${cleanKey}`;
  }
  return `/${cleanKey}`;
}

function hmacSha256(key: Buffer | string, data: string): Buffer {
  return createHmac("sha256", key).update(data).digest();
}

function sha256Hex(data: string): string {
  return createHash("sha256").update(data).digest("hex");
}

function encodeRfc3986(segment: string): string {
  return encodeURIComponent(segment).replace(
    /[!'()*]/g,
    (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`,
  );
}

/**
 * Generates an AWS S3-compatible SigV4 presigned GET or PUT URL for Cloudflare R2
 * (zero egress costs, `region = "auto"`, `service = "s3"`).
 */
export function createPresignedR2Url(params: {
  method: "GET" | "PUT";
  objectKey: string;
  expiresSeconds?: number;
  now?: Date;
  cfg?: R2Config;
}): string | null {
  const cfg = params.cfg ?? getR2ConfigFromEnv();
  if (!cfg) return null;

  const expires = Math.max(60, Math.min(604_800, params.expiresSeconds ?? 900));
  const now = params.now ?? new Date();
  const iso = now.toISOString().replace(/[:-]|\.\d{3}/g, "");
  const dateStamp = iso.slice(0, 8);
  const amzDate = `${dateStamp}T${iso.slice(8, 14)}Z`;
  const region = "auto";
  const service = "s3";
  const host = `${cfg.accountId}.r2.cloudflarestorage.com`;

  const encodedKey = params.objectKey
    .replace(/^\/+/, "")
    .split("/")
    .map(encodeRfc3986)
    .join("/");
  const canonicalUri = `/${encodeRfc3986(cfg.bucketName)}/${encodedKey}`;
  const credentialScope = `${dateStamp}/${region}/${service}/aws4_request`;

  const queryPairs: [string, string][] = [
    ["X-Amz-Algorithm", "AWS4-HMAC-SHA256"],
    ["X-Amz-Credential", `${cfg.accessKeyId}/${credentialScope}`],
    ["X-Amz-Date", amzDate],
    ["X-Amz-Expires", String(expires)],
    ["X-Amz-SignedHeaders", "host"],
  ];
  queryPairs.sort((a, b) => a[0].localeCompare(b[0]));
  const canonicalQuery = queryPairs
    .map(([k, v]) => `${encodeRfc3986(k)}=${encodeRfc3986(v)}`)
    .join("&");

  const canonicalHeaders = `host:${host}\n`;
  const canonicalRequest = [
    params.method,
    canonicalUri,
    canonicalQuery,
    canonicalHeaders,
    "host",
    "UNSIGNED-PAYLOAD",
  ].join("\n");

  const stringToSign = [
    "AWS4-HMAC-SHA256",
    amzDate,
    credentialScope,
    sha256Hex(canonicalRequest),
  ].join("\n");

  const kDate = hmacSha256(`AWS4${cfg.secretAccessKey}`, dateStamp);
  const kRegion = hmacSha256(kDate, region);
  const kService = hmacSha256(kRegion, service);
  const kSigning = hmacSha256(kService, "aws4_request");
  const signature = createHmac("sha256", kSigning).update(stringToSign).digest("hex");

  return `https://${host}${canonicalUri}?${canonicalQuery}&X-Amz-Signature=${signature}`;
}
