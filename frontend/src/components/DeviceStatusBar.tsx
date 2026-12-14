import React, { useState, useEffect, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { DeviceConnectionState, UsbDeviceInfo } from '../types';

type DeviceStatus = 'disconnected' | 'stlink' | 'dfu' | 'both';

interface DeviceStatusBarProps {
  onStatusChange?: (state: DeviceConnectionState) => void;
}

function classifyDevice(device: UsbDeviceInfo): 'stlink' | 'dfu' | null {
  const type = device.device_type.toLowerCase();
  if (type.includes('st-link') || type.includes('swd')) {
    return 'stlink';
  }
  if (type.includes('dfu') || type.includes('bootloader')) {
    return 'dfu';
  }
  return null;
}

export const DeviceStatusBar: React.FC<DeviceStatusBarProps> = ({ onStatusChange }) => {
  const [devices, setDevices] = useState<UsbDeviceInfo[]>([]);
  const [usbError, setUsbError] = useState<string | null>(null);

  const refreshDevices = useCallback(async () => {
    try {
      const current = await invoke<UsbDeviceInfo[]>('get_usb_devices');
      setDevices(current.filter((d) => classifyDevice(d) !== null));
      setUsbError(null);
    } catch (err) {
      console.error('Failed to enumerate USB devices:', err);
      setUsbError(String(err));
    }
  }, []);

  useEffect(() => {
    refreshDevices();
    const intervalId = window.setInterval(refreshDevices, 2000);

    let unlistenConnected: (() => void) | undefined;
    let unlistenDisconnected: (() => void) | undefined;
    let disposed = false;

    const setupListeners = async () => {
      try {
        const unConnected = await listen<UsbDeviceInfo>('usb-device-connected', () => {
          refreshDevices();
        });
        const unDisconnected = await listen<UsbDeviceInfo>('usb-device-disconnected', () => {
          refreshDevices();
        });
        if (disposed) {
          unConnected();
          unDisconnected();
        } else {
          unlistenConnected = unConnected;
          unlistenDisconnected = unDisconnected;
        }
      } catch (err) {
        console.warn('USB event listener unavailable:', err);
      }
    };

    setupListeners();

    return () => {
      disposed = true;
      window.clearInterval(intervalId);
      if (unlistenConnected) unlistenConnected();
      if (unlistenDisconnected) unlistenDisconnected();
    };
  }, [refreshDevices]);

  const stlinkConnected = devices.some((d) => classifyDevice(d) === 'stlink');
  const dfuConnected = devices.some((d) => classifyDevice(d) === 'dfu');

  useEffect(() => {
    onStatusChange?.({ stlinkConnected, dfuConnected });
  }, [stlinkConnected, dfuConnected, onStatusChange]);

  const status: DeviceStatus =
    stlinkConnected && dfuConnected
      ? 'both'
      : stlinkConnected
        ? 'stlink'
        : dfuConnected
          ? 'dfu'
          : 'disconnected';

  const getStatusConfig = () => {
    if (usbError) {
      return {
        text: 'USB detection unavailable (open inside the ANSA Flasher app window, not a browser)',
        indicatorStyle: 'bg-amber-500 shadow-[0_0_10px_rgba(245,158,11,0.8)]',
        textStyle: 'text-amber-300',
      };
    }

    switch (status) {
      case 'both':
        return {
          text: 'ST-Link (SWD) & STM32 BOOTLOADER (DFU) Connected',
          indicatorStyle: 'bg-emerald-500 shadow-[0_0_10px_rgba(16,185,129,0.8)]',
          textStyle: 'text-emerald-400',
        };
      case 'stlink':
        return {
          text: 'ST-Link (SWD) Connected',
          indicatorStyle: 'bg-green-500 shadow-[0_0_10px_rgba(34,197,94,0.8)]',
          textStyle: 'text-green-400',
        };
      case 'dfu':
        return {
          text: 'STM32 BOOTLOADER (DFU) Connected',
          indicatorStyle: 'bg-blue-500 shadow-[0_0_10px_rgba(59,130,246,0.8)]',
          textStyle: 'text-blue-400',
        };
      case 'disconnected':
      default:
        return {
          text: 'No STM32 Programmer or DFU Device Detected',
          indicatorStyle: 'bg-red-500 shadow-[0_0_10px_rgba(239,68,68,0.8)]',
          textStyle: 'text-red-400',
        };
    }
  };

  const config = getStatusConfig();

  return (
    <div className="fixed bottom-0 left-0 w-full h-12 flex items-center justify-between px-6 bg-slate-900 border-t border-slate-700 shadow-[0_-4px_15px_rgba(0,0,0,0.3)] z-40 font-sans">
      <div className="flex items-center gap-3 min-w-0">
        <div className={`w-3 h-3 shrink-0 rounded-full transition-all duration-300 ${config.indicatorStyle}`} />
        <span className={`text-sm font-semibold tracking-wide truncate transition-colors duration-300 ${config.textStyle}`}>
          {config.text}
        </span>
      </div>

      <button
        type="button"
        onClick={refreshDevices}
        className="px-3 py-1 shrink-0 text-xs font-medium bg-slate-800 hover:bg-slate-700 text-slate-300 border border-slate-600 rounded transition-all active:scale-95"
      >
        Refresh USB
      </button>
    </div>
  );
};
