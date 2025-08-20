use anyhow::Result;
use chrono::Utc;
use colored::*; // оформление консоли
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio::sync::RwLock;
use uuid::Uuid;

// Модули домена
use daily1::{AuthService, User, UserRole, Teacher, Student, Grade, Blockchain};
use serde::{Serialize, Deserialize};

const DEFAULT_LISTEN: &str = "0.0.0.0:7000";
const DEFAULT_BOOTSTRAP: &str = "127.0.0.1:7000"; // общий пир по умолчанию

fn center_line(s: &str) -> String {
	let width: usize = 80;
	let len = s.chars().count();
	if len >= width { s.to_string() } else {
		let pad = (width - len) / 2;
		format!("{space}{text}", space = " ".repeat(pad), text = s)
	}
}

// Глобальное состояние узла: пользователи/роли/оценки + блокчейн
#[derive(Serialize, Deserialize)]
struct NodeState {
	users: Vec<User>,
	teachers: Vec<Teacher>,
	students: Vec<Student>,
	grades: Vec<Grade>,
	chain: Blockchain,
}

impl Default for NodeState {
	fn default() -> Self {
		Self { users: vec![], teachers: vec![], students: vec![], grades: vec![], chain: Blockchain::new() }
	}
}

type SharedState = Arc<RwLock<NodeState>>;

const SNAPSHOT: &str = "state.snapshot";

fn rebuild_state_from_chain(state: &mut NodeState) {
	let mut users: Vec<User> = Vec::new();
	let mut teachers: Vec<Teacher> = Vec::new();
	let mut students: Vec<Student> = Vec::new();
	let mut grades: Vec<Grade> = Vec::new();

	for block in state.chain.get_chain().iter() {
		for tx in &block.transactions {
			match tx {
				daily1::Transaction::AddUser(u) => users.push(u.clone()),
				daily1::Transaction::UpdateUser(u) => {
					if let Some(x) = users.iter_mut().find(|x| x.id == u.id) { *x = u.clone(); }
				},
				daily1::Transaction::DeleteUser(id) => users.retain(|x| &x.id != id),
				daily1::Transaction::AddTeacher(t) => teachers.push(t.clone()),
				daily1::Transaction::UpdateTeacher(t) => {
					if let Some(x) = teachers.iter_mut().find(|x| x.id == t.id) { *x = t.clone(); }
				},
				daily1::Transaction::DeleteTeacher(id) => teachers.retain(|x| &x.id != id),
				daily1::Transaction::AddStudent(st) => students.push(st.clone()),
				daily1::Transaction::UpdateStudent(stu) => {
					if let Some(x) = students.iter_mut().find(|x| x.id == stu.id) { *x = stu.clone(); }
				},
				daily1::Transaction::DeleteStudent(id) => students.retain(|x| &x.id != id),
				daily1::Transaction::AddGrade(g) => grades.push(g.clone()),
				daily1::Transaction::UpdateGrade(id, g) => {
					if let Some(x) = grades.iter_mut().find(|x| &x.id == id) { *x = g.clone(); }
				},
				daily1::Transaction::DeleteGrade(id) => grades.retain(|x| &x.id != id),
				_ => {}
			}
		}
	}

	state.users = users;
	state.teachers = teachers;
	state.students = students;
	state.grades = grades;
}

#[tokio::main]
async fn main() -> Result<()> {
	println!("{}", center_line("Школьный дневник (консоль, P2P, PoA)").bold().bright_cyan());
	let state = Arc::new(RwLock::new(NodeState::default()));
	// Загружаем снапшот если есть
	if Path::new(SNAPSHOT).exists() {
		if let Ok(bytes) = fs::read(SNAPSHOT) {
			if let Ok(loaded) = bincode::deserialize::<NodeState>(&bytes) {
				*state.write().await = loaded;
				println!("{}", center_line("Загружено состояние из snapshot").bright_green());
			}
		}
	}
	// Добавляем админа, если отсутствует
	{
		let mut s = state.write().await;
		if !s.users.iter().any(|u| matches!(u.role, UserRole::Admin)) {
			let admin = AuthService::create_user("admin".into(), "admin123".into(), "Администратор".into(), UserRole::Admin, None)?;
			s.users.push(admin);
		}
	}

	// Канал для широковещательной рассылки новых сообщений (строки)
	let (tx, _rx) = broadcast::channel::<String>(100);

	// Адрес прослушивания
	let listen_addr: SocketAddr = std::env::var("LISTEN_ADDR")
		.unwrap_or_else(|_| DEFAULT_LISTEN.to_string())
		.parse()
		.unwrap();

	// Запускаем сетевой сервер узла (P2P)
	tokio::spawn(run_p2p_server(state.clone(), tx.clone(), listen_addr));

	// Автопиринг: ЖЕСТКО — все ноды подключаются к одному bootstrap-пиру 127.0.0.1:7000
	let initial_peers: Vec<String> = vec![DEFAULT_BOOTSTRAP.to_string()];
	for p in initial_peers {
		if let Ok(addr) = p.parse::<SocketAddr>() {
			// избегаем подключения к самому себе
			if addr == listen_addr { continue; }
			let st = state.clone(); let txc = tx.clone();
			tokio::spawn(async move { let _ = connect_outbound(st, txc, addr).await; });
		}
	}

	// Консольное меню локального узла
	console_menu(state.clone(), tx.clone()).await?;
	Ok(())
}

// Сохранение снапшота на диск
async fn save_snapshot(state: SharedState) -> Result<()> {
	let bytes = bincode::serialize(&*state.read().await)?;
	fs::write(SNAPSHOT, bytes)?;
	Ok(())
}

// ===================== P2P СЕТЬ =====================
async fn run_p2p_server(state: SharedState, tx: broadcast::Sender<String>, addr: SocketAddr) -> Result<()> {
	let listener = TcpListener::bind(addr).await?;
	println!("{} {}", "[P2P]".bright_yellow(), format!("listening on {}", addr));
	loop {
		let (socket, peer) = listener.accept().await?;
		println!("{} {}", "[P2P]".bright_yellow(), format!("peer connected: {}", peer));
		let st = state.clone();
		let txc = tx.clone();
		let mut rx = tx.subscribe();
		tokio::spawn(async move {
			if let Err(e) = handle_peer(st, txc, &mut rx, socket).await { eprintln!("[P2P] error: {}", e); }
		});
	}
}

async fn connect_outbound(state: SharedState, tx: broadcast::Sender<String>, addr: SocketAddr) -> Result<()> {
	if let Ok(stream) = TcpStream::connect(addr).await {
		println!("{} {}", "[P2P]".bright_yellow(), format!("connected to {}", addr));
		let ( _r, mut w) = stream.into_split();
		let mut rx = tx.subscribe();
		w.write_all(b"chain_request\n").await.ok();
		// Отправитель: ретранслирует локальные сообщения на пира
		tokio::spawn(async move {
			while let Ok(msg) = rx.recv().await {
				let _ = w.write_all(msg.as_bytes()).await; let _ = w.write_all(b"\n").await;
			}
		});
	}
	Ok(())
}

async fn handle_peer(state: SharedState, tx: broadcast::Sender<String>, rx: &mut broadcast::Receiver<String>, mut socket: TcpStream) -> Result<()> {
	let (r, mut w) = socket.split();
	let mut reader = BufReader::new(r);
	let mut line = String::new();
	loop {
		tokio::select! {
			res = reader.read_line(&mut line) => {
				let n = res?; if n==0 { break; }
				let msg = line.trim().to_string();
				line.clear();
				if msg == "chain_request" { // отправляем локальную цепочку
					let s = state.read().await; let json = serde_json::to_string(s.chain.get_chain()).unwrap_or("[]".into());
					let payload = format!("chain {}", json);
					w.write_all(payload.as_bytes()).await.ok(); w.write_all(b"\n").await.ok();
					continue;
				}
				apply_network_message(state.clone(), &msg).await.ok();
				tx.send(msg).ok();
			}
			Ok(msg) = rx.recv() => {
				w.write_all(msg.as_bytes()).await?;
				w.write_all(b"\n").await?;
			}
		}
	}
	Ok(())
}

async fn apply_network_message(state: SharedState, msg: &str) -> Result<()> {
	if let Some(rest) = msg.strip_prefix("chain ") {
		if let Ok(remote_chain) = serde_json::from_str::<Vec<daily1::Block>>(rest) {
			let mut s = state.write().await;
			if s.chain.try_replace_chain(remote_chain) {
				rebuild_state_from_chain(&mut s);
				drop(s);
				let _ = save_snapshot(state.clone()).await;
			}
		}
	}
	Ok(())
}

// ===================== КОНСОЛЬ =====================
async fn console_menu(state: SharedState, tx: broadcast::Sender<String>) -> Result<()> {
	loop {
		println!("\n{}", center_line("═════ Меню узла ═════").bold().bright_blue());
		println!("{}", center_line("1. Войти (админ/учитель/ученик)").bright_white());
		println!("{}", center_line("2. Показать длину цепочки").bright_white());
		println!("{}", center_line("3. Выход").bright_white());
		print!("{} ", center_line("Выбор:").bright_green()); io::stdout().flush().unwrap();
		let c = read_line();
		match c.trim() {
			"1" => login_flow(state.clone(), tx.clone()).await?,
			"2" => { let s = state.read().await; println!("{} {}", center_line("Длина цепочки:").bright_cyan(), s.chain.get_chain().len()); }
			"3" => break,
			_ => println!("{}", center_line("Неверный выбор").bright_yellow()),
		}
	}
	Ok(())
}

async fn login_flow(state: SharedState, tx: broadcast::Sender<String>) -> Result<()> {
	print!("{} ", center_line("Логин:").bright_green()); io::stdout().flush().unwrap(); let username = read_line();
	print!("{} ", center_line("Пароль:").bright_green()); io::stdout().flush().unwrap(); let password = read_line();
	let mut who = None;
	{
		let s = state.read().await;
		if let Some(u) = s.users.iter().find(|u| u.username == username.trim()) {
			if AuthService::verify_password(password.trim(), &u.password_hash).unwrap_or(false) { who = Some(u.clone()); }
		}
	}
	if let Some(user) = who {
		match user.role {
			UserRole::Admin => admin_menu(state, tx).await?,
			UserRole::Teacher => teacher_menu(state, tx, user.id).await?,
			UserRole::Student => student_menu(state, user.id).await?,
		}
	} else { println!("{}", center_line("Неверные учетные данные").bright_red()); }
	Ok(())
}

// ============== Админ ==============
async fn admin_menu(state: SharedState, tx: broadcast::Sender<String>) -> Result<()> {
	loop {
		println!("\n{}", center_line("Панель администратора").bold().bright_magenta());
		println!("{}", center_line("1. Добавить учителя"));
		println!("{}", center_line("2. Добавить ученика"));
		println!("{}", center_line("3. Список учителей"));
		println!("{}", center_line("4. Список учеников"));
		println!("{}", center_line("5. Назад"));
		print!("{} ", center_line("Выбор:").bright_green()); io::stdout().flush().unwrap();
		match read_line().trim() {
			"1" => admin_add_teacher(state.clone(), tx.clone()).await?,
			"2" => admin_add_student(state.clone(), tx.clone()).await?,
			"3" => admin_list_teachers(state.clone()).await?,
			"4" => admin_list_students(state.clone()).await?,
			"5" => break,
			_ => println!("{}", center_line("Неверный выбор").bright_yellow()),
		}
	}
	Ok(())
}

async fn admin_add_teacher(state: SharedState, tx: broadcast::Sender<String>) -> Result<()> {
	print!("Логин учителя: "); io::stdout().flush().unwrap(); let username = read_line();
	print!("Пароль: "); io::stdout().flush().unwrap(); let password = read_line();
	print!("Имя: "); io::stdout().flush().unwrap(); let name = read_line();
	print!("Предмет: "); io::stdout().flush().unwrap(); let subject = read_line();
	print!("Группа: "); io::stdout().flush().unwrap(); let group = read_line();
	let user = AuthService::create_user(username.trim().into(), password.trim().into(), name.trim().into(), UserRole::Teacher, None)?;
	let teacher = Teacher { id: Uuid::new_v4().to_string(), user_id: user.id.clone(), subjects: vec![subject.trim().into()], groups: vec![group.trim().into()], classes: vec![] };
	{
		let mut s = state.write().await;
		s.users.push(user.clone());
		s.teachers.push(teacher.clone());
		s.chain.add_transaction(daily1::Transaction::AddUser(user));
		s.chain.add_transaction(daily1::Transaction::AddTeacher(teacher));
		let _ = s.chain.mine_block("admin");
	}
	save_snapshot(state.clone()).await?;
	if let Ok(json) = serde_json::to_string(&state.read().await.chain.get_chain()) { let _ = tx.send(format!("chain {}", json)); }
	println!("{}", center_line("Учитель добавлен").bright_green());
	Ok(())
}

async fn admin_add_student(state: SharedState, tx: broadcast::Sender<String>) -> Result<()> {
	print!("Логин ученика: "); io::stdout().flush().unwrap(); let username = read_line();
	print!("Пароль: "); io::stdout().flush().unwrap(); let password = read_line();
	print!("Имя: "); io::stdout().flush().unwrap(); let name = read_line();
	print!("Класс (напр. 10А): "); io::stdout().flush().unwrap(); let class = read_line();
	print!("Группа: "); io::stdout().flush().unwrap(); let group = read_line();
	print!("Год обучения (1..11): "); io::stdout().flush().unwrap(); let grade_s = read_line(); let grade: u8 = grade_s.trim().parse().unwrap_or(1);
	let user = AuthService::create_user(username.trim().into(), password.trim().into(), name.trim().into(), UserRole::Student, None)?;
	let student = Student { id: Uuid::new_v4().to_string(), user_id: user.id.clone(), class: class.trim().into(), group: group.trim().into(), grade };
	{
		let mut s = state.write().await;
		s.users.push(user.clone()); s.students.push(student.clone());
		s.chain.add_transaction(daily1::Transaction::AddUser(user));
		s.chain.add_transaction(daily1::Transaction::AddStudent(student));
		let _ = s.chain.mine_block("admin");
	}
	save_snapshot(state.clone()).await?;
	if let Ok(json) = serde_json::to_string(&state.read().await.chain.get_chain()) { let _ = tx.send(format!("chain {}", json)); }
	println!("{}", center_line("Ученик добавлен").bright_green());
	Ok(())
}

async fn admin_list_teachers(state: SharedState) -> Result<()> {
	let s = state.read().await;
	println!("\n{}", center_line("Учителя:").bold().bright_magenta());
	for (i, t) in s.teachers.iter().enumerate() {
		let name = s.users.iter().find(|u| u.id == t.user_id).map(|u| u.name.clone()).unwrap_or("?".into());
		println!("{}", center_line(&format!("{}. {} — предметы: {:?}, группы: {:?}", i+1, name, t.subjects, t.groups)));
	}
	Ok(())
}

async fn admin_list_students(state: SharedState) -> Result<()> {
	let s = state.read().await;
	println!("\n{}", center_line("Ученики:").bold().bright_magenta());
	for (i, st) in s.students.iter().enumerate() {
		let name = s.users.iter().find(|u| u.id == st.user_id).map(|u| u.name.clone()).unwrap_or("?".into());
		println!("{}", center_line(&format!("{}. {} — класс: {}, группа: {}, год: {}", i+1, name, st.class, st.group, st.grade)));
	}
	Ok(())
}

// ============== Учитель ==============
async fn teacher_menu(state: SharedState, tx: broadcast::Sender<String>, teacher_user_id: String) -> Result<()> {
	loop {
		println!("\n{}", center_line("Панель учителя").bold().bright_magenta());
		println!("{}", center_line("1. Список моих учеников"));
		println!("{}", center_line("2. Поставить оценку"));
		println!("{}", center_line("3. Назад"));
		print!("{} ", center_line("Выбор:").bright_green()); io::stdout().flush().unwrap();
		match read_line().trim() {
			"1" => teacher_list_my_students(state.clone(), &teacher_user_id).await?,
			"2" => teacher_add_grade_flow(state.clone(), tx.clone(), &teacher_user_id).await?,
			"3" => break,
			_ => println!("{}", center_line("Неверный выбор").bright_yellow()),
		}
	}
	Ok(())
}

async fn teacher_list_my_students(state: SharedState, teacher_user_id: &str) -> Result<()> {
	let s = state.read().await;
	let my = s.teachers.iter().find(|t| t.user_id == teacher_user_id);
	if let Some(t) = my {
		println!("\n{} {:?}", center_line("Мои группы:").bright_cyan(), t.groups);
		for g in &t.groups {
			for st in s.students.iter().filter(|st| &st.group == g) {
				let name = s.users.iter().find(|u| u.id == st.user_id).map(|u| u.name.clone()).unwrap_or("?".into());
				println!("{}", center_line(&format!("- {} (класс {}, группа {}, user_id: {})", name, st.class, st.group, st.user_id)));
			}
		}
	} else { println!("{}", center_line("Профиль учителя не найден").bright_red()); }
	Ok(())
}

async fn teacher_add_grade_flow(state: SharedState, tx: broadcast::Sender<String>, teacher_user_id: &str) -> Result<()> {
	// 1) Читаем профиль учителя и его группы
	let (groups, subject) = {
		let s = state.read().await;
		if let Some(t) = s.teachers.iter().find(|t| t.user_id == teacher_user_id) {
			let subject = t.subjects.get(0).cloned().unwrap_or_else(|| "предмет".into());
			(t.groups.clone(), subject)
		} else {
			println!("{}", center_line("Профиль учителя не найден").bright_red());
			return Ok(());
		}
	};

	if groups.is_empty() {
		println!("{}", center_line("У вас не указаны группы").bright_yellow());
		return Ok(());
	}

	// 2) Выбор группы
	println!("\n{}", center_line("Выберите группу:").bright_cyan());
	for (i, g) in groups.iter().enumerate() { println!("{}", center_line(&format!("{}. {}", i+1, g))); }
	print!("{} ", center_line("Номер группы:").bright_green()); io::stdout().flush().unwrap();
	let gsel = read_line();
	let gidx = gsel.trim().parse::<usize>().ok().and_then(|i| if i>=1 && i<=groups.len() { Some(i-1) } else { None });
	let selected_group = match gidx { Some(i) => groups[i].clone(), None => { println!("{}", center_line("Неверный номер группы").bright_red()); return Ok(()); } };

	// 3) Список учеников выбранной группы
	let students_in_group = {
		let s = state.read().await;
		let list: Vec<(usize, Student, String)> = s.students.iter()
			.filter(|st| st.group == selected_group)
			.enumerate()
			.map(|(i, st)| {
				let name = s.users.iter().find(|u| u.id == st.user_id).map(|u| u.name.clone()).unwrap_or("?".into());
				(i+1, st.clone(), name)
			})
			.collect();
		list
	};

	if students_in_group.is_empty() {
		println!("{}", center_line("В выбранной группе нет учеников").bright_yellow());
		return Ok(());
	}

	println!("\n{}", center_line(&format!("Ученики группы {}:", selected_group)).bright_cyan());
	for (i, st, name) in &students_in_group {
		println!("{}", center_line(&format!("{}. {} (user_id: {}, класс {})", i, name, st.user_id, st.class)));
	}

	// 4) Выбор ученика
	print!("{} ", center_line("Номер ученика или user_id:").bright_green()); io::stdout().flush().unwrap();
	let sel = read_line();
	let picked_student_id = if let Ok(i) = sel.trim().parse::<usize>() {
		students_in_group.iter().find(|(n, _, _)| *n == i).map(|(_, st, _)| st.user_id.clone())
	} else {
		Some(sel.trim().to_string())
	};
	let picked_student_id = match picked_student_id { Some(id) => id, None => { println!("{}", center_line("Неверный выбор ученика").bright_red()); return Ok(()); } };

	// 5) Ввод оценки и комментария
	print!("{} ", center_line("Оценка (1-5):").bright_green()); io::stdout().flush().unwrap(); let g = read_line(); let g: u8 = g.trim().parse().unwrap_or(3);
	print!("{} ", center_line("Комментарий:").bright_green()); io::stdout().flush().unwrap(); let comment = read_line();

	// 6) Запись оценки (write-лок только на момент изменения состояния)
	{
		let mut s = state.write().await;
		if let Some(student) = s.students.iter().find(|st| st.user_id == picked_student_id) {
			let grade = Grade { id: Uuid::new_v4().to_string(), student_id: student.id.clone(), teacher_id: teacher_user_id.into(), subject, grade: g, comment: comment.trim().into(), timestamp: Utc::now().to_rfc3339(), created_at: Utc::now().to_rfc3339() };
			s.grades.push(grade.clone());
			s.chain.add_transaction(daily1::Transaction::AddGrade(grade));
			let _ = s.chain.mine_block(teacher_user_id);
		} else {
			println!("{}", center_line("Ученик не найден").bright_red());
		}
	}

	// 7) Сохраняем и рассылаем
	save_snapshot(state.clone()).await?;
	if let Ok(json) = serde_json::to_string(&state.read().await.chain.get_chain()) { let _ = tx.send(format!("chain {}", json)); }
	println!("{}", center_line("Оценка добавлена (если ученик найден)").bright_green());
	Ok(())
}

// ============== Ученик ==============
async fn student_menu(state: SharedState, student_user_id: String) -> Result<()> {
	loop {
		println!("\n{}", center_line("Панель ученика").bold().bright_magenta());
		println!("{}", center_line("1. Мои оценки"));
		println!("{}", center_line("2. Назад"));
		print!("{} ", center_line("Выбор:").bright_green()); io::stdout().flush().unwrap();
		match read_line().trim() {
			"1" => student_list_my_grades(state.clone(), &student_user_id).await?,
			"2" => break,
			_ => println!("{}", center_line("Неверный выбор").bright_yellow()),
		}
	}
	Ok(())
}

async fn student_list_my_grades(state: SharedState, student_user_id: &str) -> Result<()> {
	let s = state.read().await;
	if let Some(student) = s.students.iter().find(|st| st.user_id == student_user_id) {
		println!("\n{}", center_line("Ваши оценки по предметам:").bold().bright_cyan());
		// Группируем по предметам, сортируем по времени
		let mut by_subject: BTreeMap<String, Vec<&Grade>> = BTreeMap::new();
		for g in s.grades.iter().filter(|g| g.student_id == student.id) {
			by_subject.entry(g.subject.clone()).or_default().push(g);
		}
		for (subject, mut list) in by_subject {
			list.sort_by_key(|g| g.timestamp.clone());
			println!("{}", center_line(&format!("Предмет: {}", subject)).bright_white());
			for g in list {
				println!("{}", center_line(&format!("- {} ({}): {}", g.timestamp, g.comment, g.grade)).bright_blue());
			}
		}
	} else { println!("{}", center_line("Профиль ученика не найден").bright_red()); }
	Ok(())
}

fn read_line() -> String { let mut s = String::new(); io::stdin().read_line(&mut s).unwrap(); s.trim_end_matches(['\n','\r']).to_string() }
