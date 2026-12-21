import {execFileSync} from 'node:child_process'
import {existsSync,readFileSync,readdirSync,writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {homedir} from 'node:os'

const entries=new Set()
const texts=new Map()
function add(label,license,directory,url){
  entries.add(label+' | '+license+' | '+url)
  const files=readdirSync(directory).filter(f=>/^(license|copying|notice|licence)(\.|_|-|$)/i.test(f))
  for(const file of files) {
    let content
    try {content=readFileSync(join(directory,file),'utf8').replace(/\r/g,'').trim()} catch {continue}
    if(!content||content.includes('\u0000'))continue
    if(!texts.has(content))texts.set(content,new Set())
    texts.get(content).add(label)
  }
}
for(const name of ['react','react-dom','scheduler','@tauri-apps/api','lucide-react','@fontsource-variable/inter','@fontsource/ibm-plex-mono']){
  const dir=join('node_modules',name)
  const pkg=JSON.parse(readFileSync(join(dir,'package.json')))
  add(name+' '+pkg.version,pkg.license,dir,'https://www.npmjs.com/package/'+name+'/v/'+pkg.version)
}

const cargoHome=process.env.CARGO_HOME||join(homedir(),'.cargo')
const registry=join(cargoHome,'registry','src')
const tree=execFileSync('cargo',['tree','--manifest-path','src-tauri/Cargo.toml','--locked','--target','x86_64-pc-windows-msvc','--edges','normal','--prefix','none','--format','{p}|{l}'],{encoding:'utf8'})
for(const row of new Set(tree.split(/\r?\n/).map(line=>line.replace(/ \(\*\)$/,'')))){
  const match=row.match(/^([\w-]+) v([^ ]+?)(?: \(proc-macro\))?\|(.+)$/)
  if(!match)continue
  const [,name,version,license]=match
  const dir=readdirSync(registry).map(index=>join(registry,index,name+'-'+version)).find(p=>existsSync(p))
  if(!dir)throw new Error('No source for '+name)
  add(name+' '+version,license,dir,'https://crates.io/crates/'+name+'/'+version)
}
const intro='Vela for Windows | Third-party notices\n\nThe application license is in LICENSE. Dependencies retain their own licenses. The following links identify the exact upstream packages and source versions, including unmodified MPL-2.0 components. The source is available from the linked package pages. ASIO is a trademark of Steinberg Media Technologies GmbH.\n\n'
writeFileSync('THIRD-PARTY.txt',intro+[...entries].sort().join('\n')+'\n'+
  [...texts].map(([body,labels])=>'\n---\n\n'+[...labels].sort().join(', ')+'\n\n'+body+'\n').join(''))
