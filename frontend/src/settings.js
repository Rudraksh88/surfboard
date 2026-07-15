import { mount } from 'svelte';
import SettingsApp from './SettingsApp.svelte';
import './tailwind.css';
import './settings.css';

export default mount(SettingsApp, { target: document.getElementById('settings') });
