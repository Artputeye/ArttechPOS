export type NetworkDeployInput = {
  ip_address: string
  hostname: string
  port: number
}

export type NetworkDeployResult = {
  success: boolean
  message: string
  output?: string | null
}

export async function deployNetwork(token: string, input: NetworkDeployInput): Promise<NetworkDeployResult> {
  const response = await fetch('/api/v1/network/deploy', {
    method: 'POST',
    credentials: 'same-origin',
    headers: {
      Authorization: 'Bearer ' + token,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(input),
  })
  const result = await response.json().catch(() => null) as NetworkDeployResult | null
  if (!response.ok || !result?.success) {
    throw new Error([result?.message || 'Network deployment failed', result?.output].filter(Boolean).join('\n'))
  }
  return result
}
