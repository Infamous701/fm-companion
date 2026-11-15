// Parses the saved sortitoutsi "FM26: Important Attributes for Every Role" page into JSON.
// Usage: node parse-sio.js <page.htm> > out.json
const fs = require('fs');
const html = fs.readFileSync(process.argv[2], 'utf8');
const body = html.slice(html.indexOf('<div class="content-body">'), html.indexOf('<div class="col-md-3">'));
const text = s => s.replace(/<[^>]+>/g, '').replace(/&nbsp;/g, ' ').replace(/&amp;/g, '&').trim();

const NAME = {
  'Jumping': 'jumping_reach', 'Team Work': 'teamwork', 'Off the Ball': 'off_the_ball', 'First Touch': 'first_touch',
  'Long Shots': 'long_shots', 'Work Rate': 'work_rate', 'Aerial Reach': 'aerial_reach', 'Command of Area': 'command_of_area',
  'One on Ones': 'one_on_ones', 'Rushing Out': 'rushing_out',
};
const attr = s => NAME[s] || s.toLowerCase().replace(/ /g, '_');

// Tokens in document order: h3 (section or phase), h4 (role), <p><strong>Key:/Preferred:/Unnecessary:</strong>, <li>.
const re = /<h3>(.*?)<\/h3>|<h4>(.*?)<\/h4>|<p><strong>(Key|Preferred|Unnecessary):<\/strong><\/p>|<li>(.*?)<\/li>/g;
let section = null, phase = null, role = null, list = null, m;
const roles = [];
while ((m = re.exec(body))) {
  if (m[1] !== undefined) {
    const t = text(m[1]);
    if (t === 'In Possession') phase = 'ip';
    else if (t === 'Out of Possession') phase = 'oop';
    else { section = t; phase = null; }
    role = null; list = null;
  } else if (m[2] !== undefined) {
    role = { section, phase, name: text(m[2]), key: [], preferable: [], unnecessary: [] };
    roles.push(role); list = null;
  } else if (m[3] !== undefined) {
    list = { Key: 'key', Preferred: 'preferable', Unnecessary: 'unnecessary' }[m[3]];
  } else if (m[4] !== undefined && role && list) {
    role[list].push(attr(text(m[4])));
  }
}
console.log(JSON.stringify(roles, null, 1));
