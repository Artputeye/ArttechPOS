export type CustomerDisplayLine = {
  name: string
  unit: string
  quantity: string
  unitPrice: number
  lineTotal: number
}

export type CustomerDisplayPaymentQr = {
  dataUrl: string
  amount: string
  recipientName: string | null
  phone: string
}

export type CustomerDisplaySnapshot = {
  lines: CustomerDisplayLine[]
  total: number
  discountTotal?: number
  currency: string
  paymentQr?: CustomerDisplayPaymentQr | null
  cashReceived?: number | null
  changeDue?: number | null
}

type CustomerDisplayMessage =
  | { type: 'snapshot'; snapshot: CustomerDisplaySnapshot }
  | { type: 'request_snapshot' }

export interface CustomerDisplayTransport {
  publish(snapshot: CustomerDisplaySnapshot): void
  requestSnapshot(): void
  onSnapshot(listener: (snapshot: CustomerDisplaySnapshot) => void): () => void
  onSnapshotRequest(listener: () => void): () => void
  close(): void
}

const LOCAL_CHANNEL_NAME = 'arttechpos.customer-display.v1'

/**
 * Local dual-screen transport. A future LAN transport can implement the same
 * interface without changing either POS or customer-display presentation.
 */
export function createLocalCustomerDisplayTransport(): CustomerDisplayTransport {
  const channel = new BroadcastChannel(LOCAL_CHANNEL_NAME)
  const snapshotListeners = new Set<(snapshot: CustomerDisplaySnapshot) => void>()
  const requestListeners = new Set<() => void>()

  channel.addEventListener('message', (event: MessageEvent<CustomerDisplayMessage>) => {
    const message = event.data
    if (!message || typeof message !== 'object') return

    if (message.type === 'request_snapshot') {
      requestListeners.forEach(listener => listener())
      return
    }

    if (message.type === 'snapshot'
      && message.snapshot
      && Array.isArray(message.snapshot.lines)
      && typeof message.snapshot.total === 'number') {
      snapshotListeners.forEach(listener => listener(message.snapshot))
    }
  })

  return {
    publish(snapshot) {
      const message: CustomerDisplayMessage = { type: 'snapshot', snapshot }
      channel.postMessage(message)
    },
    requestSnapshot() {
      const message: CustomerDisplayMessage = { type: 'request_snapshot' }
      channel.postMessage(message)
    },
    onSnapshot(listener) {
      snapshotListeners.add(listener)
      return () => snapshotListeners.delete(listener)
    },
    onSnapshotRequest(listener) {
      requestListeners.add(listener)
      return () => requestListeners.delete(listener)
    },
    close() {
      snapshotListeners.clear()
      requestListeners.clear()
      channel.close()
    },
  }
}
