import {onRequestGet as tweet} from './functions/api/tweet.js';
import {onRequestGet as media} from './functions/api/media.js';
export default {async fetch(request,env){const path=new URL(request.url).pathname;if(request.method==='GET'&&path==='/api/tweet')return tweet({request});if(request.method==='GET'&&path==='/api/media')return media({request});return env.ASSETS.fetch(request);}};
