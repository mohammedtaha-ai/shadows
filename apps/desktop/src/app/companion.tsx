import React from 'react';
import {createRoot} from 'react-dom/client';
import {DesktopCompanion} from '../features/companion/DesktopCompanion';
import {followLanguage} from '../platform/language';
followLanguage();
createRoot(document.getElementById('root')!).render(<DesktopCompanion/>);
