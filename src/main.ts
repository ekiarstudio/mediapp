import { mount } from 'svelte';
import App from './App.svelte';
import './design/fonts.ts';
import './design/base.css';

const target = document.getElementById('app');
if (!target) throw new Error('index.html has no element with the id "app".');

export default mount(App, { target });
