export function webSocketUrl(protocol: string, host: string): string {
  const socketProtocol = protocol === "https:" ? "wss:" : "ws:";
  return `${socketProtocol}//${host}/ws`;
}
