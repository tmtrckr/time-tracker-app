import { invoke } from './utils';

export const windowApi = {
  showMainWindow: (): Promise<void> => {
    return invoke('show_main_window');
  },
  
  hideMainWindow: (): Promise<void> => {
    return invoke('hide_main_window');
  },
};
