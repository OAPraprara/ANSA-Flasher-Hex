import { Board } from '../types';

export const SUPPORTED_BOARDS: Board[] = [
  {
    id: 'ansa-blackpill-f411',
    name: 'STM32F411 (Black Pill)',
    mcu: 'STM32F411CE',
    mcuId: 'stm32f411',
    flashSizeKB: 512,
    supportedTransports: ['dfu', 'swd'],
    defaultTransport: 'dfu',
    notes: 'Supports direct USB DFU (BOOT0=1 + Reset) or ST-Link SWD.',
  },
  {
    id: 'ansa-f446re',
    name: 'STM32F446RE (Nucleo-64)',
    mcu: 'STM32F446RE',
    mcuId: 'stm32f446re',
    flashSizeKB: 512,
    supportedTransports: ['swd', 'dfu'],
    defaultTransport: 'swd',
    notes: 'Uses onboard ST-Link (SWD) by default; also supports USB DFU.',
  },
  {
    id: 'ansa-f401',
    name: 'STM32F401 (Black Pill / Nucleo)',
    mcu: 'STM32F401CC / RE',
    mcuId: 'stm32f401',
    flashSizeKB: 512,
    supportedTransports: ['dfu', 'swd'],
    defaultTransport: 'dfu',
    notes: 'Supports direct USB DFU (BOOT0=1 + Reset) or ST-Link SWD.',
  },
  {
    id: 'ansa-f103',
    name: 'STM32F103 (Blue Pill / Nucleo)',
    mcu: 'STM32F103C8 / CB',
    mcuId: 'stm32f103',
    flashSizeKB: 128,
    supportedTransports: ['swd'],
    defaultTransport: 'swd',
    notes: 'Flashes via ST-Link (SWD). Factory ROM has no USB DFU bootloader.',
  },
];
