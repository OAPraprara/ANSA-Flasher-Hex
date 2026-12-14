export type FlashTransport = 'swd' | 'dfu';

export interface Board {
  id: string;
  name: string;
  mcu: string;
  mcuId: string;
  flashSizeKB: number;
  supportedTransports: FlashTransport[];
  defaultTransport: FlashTransport;
  notes: string;
}

export interface HexFileInfo {
  path: string;
  name: string;
  fileSizeBytes: number;
  startAddress: number;
  endAddress: number;
  imageSizeBytes: number;
  segmentCount: number;
}

export interface UsbDeviceInfo {
  vendor_id: number;
  product_id: number;
  device_type: string;
}

export interface DeviceConnectionState {
  stlinkConnected: boolean;
  dfuConnected: boolean;
}
