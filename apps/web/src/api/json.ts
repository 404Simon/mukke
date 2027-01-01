export function parseJson<T>(raw: string): T {
  return JSON.parse(raw) as T;
}

export async function readJson<T>(response: Response): Promise<T> {
  return (await response.json()) as T;
}
