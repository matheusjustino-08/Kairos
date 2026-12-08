const BASE_PATH = (process.env.NEXT_PUBLIC_BASE_PATH ?? "").replace(/\/+$/, "");

export function getBasePath(): string {
  return BASE_PATH;
}

export function withBasePath(targetPath: string): string {
  if (!targetPath.startsWith("/")) {
    return targetPath;
  }
  if (!BASE_PATH) {
    return targetPath;
  }
  if (targetPath === BASE_PATH || targetPath.startsWith(`${BASE_PATH}/`)) {
    return targetPath;
  }
  return `${BASE_PATH}${targetPath}`;
}
