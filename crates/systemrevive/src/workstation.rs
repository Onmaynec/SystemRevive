//! Small-screen terminal workstation. Remote state changes remain CLI-only.
use crate::{Action,Cli,Profiles,engine::Target,execute,save_report,clean};
use crossterm::{event::{self,Event,KeyCode,KeyEventKind,KeyModifiers},execute as terminal_execute,
    terminal::{enable_raw_mode,disable_raw_mode,EnterAlternateScreen,LeaveAlternateScreen}};
use ratatui::{backend::CrosstermBackend,layout::{Constraint,Direction,Layout},
    style::{Color,Modifier,Style},widgets::{Block,Borders,List,ListItem,ListState,Paragraph,Wrap},Terminal};
use serde_json::{json,Value};
use std::{io::{self,IsTerminal,Read},path::{Path,PathBuf},time::Duration};
use tokio::task::JoinHandle;

struct TerminalGuard;
impl Drop for TerminalGuard {
    fn drop(&mut self){
        let _=disable_raw_mode();
        let _=terminal_execute!(io::stdout(),LeaveAlternateScreen,crossterm::cursor::Show);
    }
}

#[derive(Clone,Copy)]
enum Prompt { Verify, Report, Journal, Save }
impl Prompt {
    fn title(self)->&'static str{
        match self{Self::Verify=>"Backup directory",Self::Report=>"Local JSON report",Self::Journal=>"Local JSONL journal",Self::Save=>"New JSON output file"}
    }
}
type JobResult=Result<(Value,bool),String>;
struct App {
    devices:Vec<(String,Target)>,
    selected:usize,
    status:String,
    report:Option<Value>,
    lines:Vec<String>,
    scroll:u16,
    show_report:bool,
    prompt:Option<(Prompt,String)>,
    job:Option<JoinHandle<JobResult>>,
}
impl App {
    fn new()->Self{
        Self{devices:vec![],selected:0,status:"Ready".into(),report:None,lines:vec![],
            scroll:0,show_report:false,prompt:None,job:None}
    }
    fn reload(&mut self,path:&Path){
        match Profiles::load(path){
            Ok(p)=>{
                self.devices=p.devices.iter().map(|(id,d)|(id.clone(),Target::of(d))).collect();
                self.selected=self.selected.min(self.devices.len().saturating_sub(1));
                self.status=format!("{} configured target(s)",self.devices.len());
            }
            Err(e)=>{self.devices.clear();self.selected=0;self.status=format!("{}; use CLI profile commands to configure targets",e);}
        }
    }
    fn begin(&mut self,cli:&Cli,action:Action){
        let local=Cli{config:cli.config.clone(),json:true,timeout:cli.timeout,command:action};
        self.start(tokio::spawn(async move{execute(&local).await}));
    }
    fn start(&mut self,job:JoinHandle<JobResult>){
        self.report=None;self.lines.clear();self.scroll=0;self.show_report=false;
        self.job=Some(job);self.status="Working... Esc cancels".into();
    }
    fn display(&mut self,v:Value,ok:bool){
        self.status=if ok{"Completed (not a system health verdict)"}else{"Incomplete or unavailable evidence"}.into();
        self.lines=report_lines(&v);
        self.report=Some(v);self.scroll=0;self.show_report=true;
    }
    fn input_done(&mut self,cli:&Cli,kind:Prompt,text:String){
        if text.trim().is_empty(){self.status="Empty path; cancelled".into();return;}
        let path=PathBuf::from(text);
        match kind{
            Prompt::Verify=>self.begin(cli,Action::BackupVerify{directory:path}),
            Prompt::Report|Prompt::Journal=>{
                let journal=matches!(kind,Prompt::Journal);
                self.start(tokio::spawn(async move{
                    tokio::task::spawn_blocking(move||read_local(&path,journal)).await.map_err(|_|"local viewer failed".to_string())?
                }));
            }
            Prompt::Save=>{
                self.status=match &self.report{
                    Some(v)=>match save_report(&path,v){Ok(())=>"Saved new JSON file".into(),Err(e)=>e},
                    None=>"No report to save".into(),
                };
            }
        }
    }
}
fn target_label(t:Target)->&'static str{
    match t{Target::Android=>"Android / ADB",Target::Linux=>"Linux / SSH",Target::Windows=>"Windows / SSH"}
}

// Preserve actual line structure only for locally generated pretty JSON;
// escape control characters and all non-ASCII content before terminal drawing.
fn report_lines(v:&Value)->Vec<String>{
    let mut lines=Vec::new();
    if let Some(a)=v.get("assessment"){
        lines.push(format!("Assessment: {}",clean(a["verdict"].as_str().unwrap_or("?"))));
        lines.push(format!("Coverage: {} / {}",a["coverage"]["available"],a["coverage"]["expected"]));
        if let Some(f)=v["findings"].as_array(){
            for item in f{
                lines.push(format!("WARNING {}: {}",clean(item["id"].as_str().unwrap_or("?")),clean(item["summary"].as_str().unwrap_or("?"))));
                lines.push(clean(item["recommendation"].as_str().unwrap_or("?")));
            }
        }
        lines.push(String::new());
    }
    lines.push("JSON evidence (may contain sensitive information):".into());
    let pretty=serde_json::to_string_pretty(v).unwrap_or_else(|_|"Cannot serialize report".into());
    // Limit display work; save retains the full in-memory result.
    lines.extend(pretty.lines().take(10000).map(|l|clean(l).chars().take(2048).collect::<String>()));
    if pretty.lines().count()>10000||pretty.lines().any(|l|l.len()>2048){
        lines.push("[Display limited; save JSON for full evidence]".into());
    }
    lines
}

fn read_local(path:&Path,journal:bool)->JobResult{
    const LIMIT:u64=1024*1024;
    let meta=std::fs::symlink_metadata(path).map_err(|_|"cannot inspect local file")?;
    if !meta.file_type().is_file(){return Err("viewer accepts regular files only".into());}
    let file=std::fs::File::open(path).map_err(|_|"cannot open local file")?;
    if !file.metadata().map_err(|_|"cannot inspect open file")?.is_file(){return Err("not a regular file".into());}
    let mut raw=String::new();
    file.take(LIMIT+1).read_to_string(&mut raw).map_err(|_|"cannot read UTF-8 local file")?;
    if raw.len() as u64>LIMIT{return Err("viewer limit is 1 MiB".into());}
    if journal{
        let mut events=Vec::new();
        for line in raw.lines().filter(|l|!l.trim().is_empty()){
            if events.len()>=4096{return Err("journal exceeds viewer event limit".into());}
            let v:Value=serde_json::from_str(line).map_err(|_|"invalid JSONL; journal may be incomplete")?;
            if v["journal_version"]!=1||v["event"].as_str().is_none(){return Err("unsupported journal record".into());}
            events.push(v);
        }
        if events.is_empty(){return Err("journal is empty".into());}
        let last=events.last().and_then(|e|e["event"].as_str()).unwrap_or("unknown").to_string();
        Ok((json!({"view":"local_journal","last_record":last,"note":"Untrusted local records; no live verification. A dispatching record may mean unknown outcome.","events":events}),true))
    }else{
        let v:Value=serde_json::from_str(&raw).map_err(|_|"invalid JSON report")?;
        if !v.is_object(){return Err("expected JSON report object".into());}
        Ok((json!({"view":"local_report","note":"Saved evidence only; no live verification.","report":v}),true))
    }
}
fn scroll_limit(lines:&[String],width:u16)->u16{
    let width=usize::from(width.saturating_sub(2)).max(1);
    lines.iter().map(|s|s.len().max(1).div_ceil(width)).sum::<usize>().saturating_sub(1).min(u16::MAX as usize) as u16
}

fn draw(frame:&mut ratatui::Frame,app:&App){
    let area=frame.area();
    if area.width<28||area.height<12{
        frame.render_widget(Paragraph::new("Terminal too small. Rotate or enlarge. q: quit"),area);
        return;
    }
    let hint_height=if area.width<50 {4}else{2};
    let layout=Layout::default().direction(Direction::Vertical)
        .constraints([Constraint::Length(2),Constraint::Min(3),Constraint::Length(hint_height),Constraint::Length(2)]).split(area);
    frame.render_widget(Paragraph::new(format!("SystemRevive {}\nPortable rescue workstation",env!("CARGO_PKG_VERSION")))
        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),layout[0]);
    if let Some((kind,text))=&app.prompt{
        frame.render_widget(Paragraph::new(format!("{}\n{}\nEnter: submit  Esc: cancel",kind.title(),clean(text)))
            .wrap(Wrap{trim:false}).block(Block::default().title("Local path").borders(Borders::ALL)),layout[1]);
    }else if app.show_report{
        frame.render_widget(Paragraph::new(app.lines.join("\n")).scroll((app.scroll.min(scroll_limit(&app.lines,area.width)),0)).wrap(Wrap{trim:false})
            .block(Block::default().title("Report / evidence").borders(Borders::ALL)),layout[1]);
    }else{
        let rows=app.devices.iter().map(|(id,t)|ListItem::new(format!("{}  {}",clean(id),target_label(*t)))).collect::<Vec<_>>();
        let mut state=ListState::default();
        if !rows.is_empty(){state.select(Some(app.selected));}
        frame.render_stateful_widget(List::new(rows).block(Block::default().title("Configured devices").borders(Borders::ALL))
            .highlight_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)).highlight_symbol("> "),layout[1],&mut state);
    }
    let keys=if app.job.is_some(){"Esc: cancel job"}else if app.prompt.is_some(){"Enter: submit | Esc: cancel"}
        else if app.show_report{"Up/Down: scroll  s: save  Esc: devices\nq: quit"}
        else{"Up/Down: select  c: check  d: diagnose  p: plan\nv: verify backup  o: report  j: journal  r: reload  q: quit"};
    frame.render_widget(Paragraph::new(keys).wrap(Wrap{trim:false}),layout[2]);
    frame.render_widget(Paragraph::new(clean(&app.status)).style(Style::default().fg(Color::Yellow)).wrap(Wrap{trim:false}),layout[3]);
}

pub async fn run(cli:&Cli)->Result<(),String>{
    if !io::stdin().is_terminal()||!io::stdout().is_terminal(){return Err("TUI requires interactive stdin and stdout".into());}
    enable_raw_mode().map_err(|_|"cannot enable terminal raw mode")?;
    let _guard=TerminalGuard;
    terminal_execute!(io::stdout(),EnterAlternateScreen).map_err(|_|"cannot enter alternate screen")?;
    let mut terminal=Terminal::new(CrosstermBackend::new(io::stdout())).map_err(|_|"cannot initialize TUI")?;
    let mut app=App::new();
    app.reload(&cli.config);
    loop{
        if app.job.as_ref().is_some_and(|j|j.is_finished()){
            let job=app.job.take().expect("finished job");
            match job.await{
                Ok(Ok((v,ok)))=>app.display(v,ok),
                Ok(Err(e))=>{app.status=e;},
                Err(_)=>{app.status="Job interrupted".into();},
            }
        }
        terminal.draw(|f|draw(f,&app)).map_err(|_|"terminal draw failed")?;
        if event::poll(Duration::ZERO).map_err(|_|"terminal input failed")?{
            if let Event::Key(key)=event::read().map_err(|_|"terminal input failed")?{
                if key.kind==KeyEventKind::Release{continue;}
                let ctrl_c=key.code==KeyCode::Char('c')&&key.modifiers.contains(KeyModifiers::CONTROL);
                if let Some(job)=app.job.as_ref(){
                    if key.code==KeyCode::Esc||ctrl_c{
                        job.abort();
                        if let Some(job)=app.job.take(){let _=job.await;}
                        app.status="Cancelled; local viewer may finish reading in background".into();
                    }
                    continue;
                }
                if ctrl_c{break;}
                if let Some((kind,mut text))=app.prompt.take(){
                    match key.code{
                        KeyCode::Esc=>{app.status="Cancelled".into();}
                        KeyCode::Enter=>app.input_done(cli,kind,text),
                        KeyCode::Backspace=>{text.pop();app.prompt=Some((kind,text));}
                        KeyCode::Char(c) if !c.is_control()&&!key.modifiers.contains(KeyModifiers::CONTROL)&&text.len()+c.len_utf8()<=1024=>{
                            text.push(c);app.prompt=Some((kind,text));
                        }
                        _=>app.prompt=Some((kind,text)),
                    }
                    continue;
                }
                let code=match key.code{KeyCode::Char(c)=>KeyCode::Char(c.to_ascii_lowercase()),other=>other};
                if code==KeyCode::Char('q'){break;}
                if app.show_report{
                    match code{
                        KeyCode::Esc=>app.show_report=false,
                        KeyCode::Up=>app.scroll=app.scroll.saturating_sub(1),
                        KeyCode::Down=>app.scroll=app.scroll.saturating_add(1).min(scroll_limit(&app.lines,terminal.size().map_err(|_|"cannot read terminal size")?.width)),
                        KeyCode::PageUp=>app.scroll=app.scroll.saturating_sub(8),
                        KeyCode::PageDown=>app.scroll=app.scroll.saturating_add(8).min(scroll_limit(&app.lines,terminal.size().map_err(|_|"cannot read terminal size")?.width)),
                        KeyCode::Home=>app.scroll=0,
                        KeyCode::Char('s')=>app.prompt=Some((Prompt::Save,String::new())),
                        _=>{},
                    }
                    continue;
                }
                match code{
                    KeyCode::Up=>app.selected=app.selected.saturating_sub(1),
                    KeyCode::Down=>app.selected=(app.selected+1).min(app.devices.len().saturating_sub(1)),
                    KeyCode::Char('r')=>app.reload(&cli.config),
                    KeyCode::Char('v')=>app.prompt=Some((Prompt::Verify,String::new())),
                    KeyCode::Char('o')=>app.prompt=Some((Prompt::Report,String::new())),
                    KeyCode::Char('j')=>app.prompt=Some((Prompt::Journal,String::new())),
                    KeyCode::Char('c'|'d'|'p')|KeyCode::Enter=>{
                        if let Some((id,_))=app.devices.get(app.selected){
                            let id=id.clone();
                            let action=match code{
                                KeyCode::Char('c')=>Action::Check{id},
                                KeyCode::Char('p')=>Action::Plan{id,output:None},
                                _=>Action::Diagnose{id,output:None},
                            };
                            app.begin(cli,action);
                        }else{app.status="No configured device selected".into();}
                    }
                    _=>{},
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    terminal.show_cursor().map_err(|_|"cannot restore cursor")?;
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn report_escapes_remote_control_characters(){
        let v=json!({"evidence":"\u{001b}[2J"});
        assert!(report_lines(&v).iter().all(|l|!l.contains('\u{001b}')));
    }
    #[test]
    fn scroll_is_bounded_by_content(){
        assert_eq!(scroll_limit(&[],40),0);
        assert_eq!(scroll_limit(&["a".repeat(80)],42),1);
    }
    #[test]
    fn small_terminal_draws_without_panicking(){
        let mut terminal=Terminal::new(ratatui::backend::TestBackend::new(20,8)).unwrap();
        terminal.draw(|f|draw(f,&App::new())).unwrap();
        let mut terminal=Terminal::new(ratatui::backend::TestBackend::new(40,18)).unwrap();
        terminal.draw(|f|draw(f,&App::new())).unwrap();
    }
}
