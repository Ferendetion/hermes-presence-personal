/**
 * Turns a provider/model pair into a readable label for Discord.
 *
 * Local/proxy providers carry no useful information for viewers
 * (e.g. `custom:local-(localhost:20128)`), so the provider prefix is dropped and
 * only the model's own identifier is shown — the same way `ag/gemini-4-hydrogen`
 * is displayed by its own client.
 */

const GENERIC_PROVIDER_PATTERNS: RegExp[] = [
  /^custom\b/,
  /^local\b/,
  /localhost/,
  /127\.0\.0\.1/,
  /0\.0\.0\.0/,
  /^http\b/,
  /openai-compatible/,
  /^unknown$/,
  /^none$/,
  /^n\/a$/,
];

export function isGenericProvider(provider: string | null | undefined): boolean {
  if (!provider) return false;
  const normalized = provider.trim().toLowerCase();
  if (normalized === '') return false;
  return GENERIC_PROVIDER_PATTERNS.some((pattern) => pattern.test(normalized));
}

export function formatModelLabel(
  model: string | null | undefined,
  provider: string | null | undefined,
): string | null {
  const cleanModel = model?.trim() ?? '';
  const cleanProvider = provider?.trim() ?? '';

  if (!cleanModel && !cleanProvider) return null;
  if (!cleanModel) return cleanProvider;

  // Model already carries its own namespace (ag/…, tokenharbor/…, openai/…)
  if (cleanModel.includes('/')) return cleanModel;

  if (!cleanProvider || isGenericProvider(cleanProvider)) return cleanModel;

  const lowerModel = cleanModel.toLowerCase();
  const lowerProvider = cleanProvider.toLowerCase();
  if (lowerModel.startsWith(`${lowerProvider}/`) || lowerModel.includes(lowerProvider)) {
    return cleanModel;
  }

  return `${cleanProvider}/${cleanModel}`;
}