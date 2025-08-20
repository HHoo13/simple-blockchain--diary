use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Debug)]
pub struct User {
	pub id: String,
	pub username: String,
	pub password_hash: String,
	pub name: String,
	pub role: UserRole,
	pub email: Option<String>,
	pub created_at: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Debug)]
pub enum UserRole {
	Admin,
	Teacher,
	Student,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Teacher {
	pub id: String,
	pub user_id: String,
	pub subjects: Vec<String>,
	pub groups: Vec<String>,
	pub classes: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Student {
	pub id: String,
	pub user_id: String,
	pub class: String,
	pub group: String,
	pub grade: u8,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Grade {
	pub id: String,
	pub student_id: String,
	pub teacher_id: String,
	pub subject: String,
	pub grade: u8,
	pub comment: String,
	pub timestamp: String,
	pub created_at: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Class {
	pub id: String,
	pub name: String,
	pub grade: u8,
	pub teacher_id: String,
	pub subject: String,
	pub students: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Group {
	pub id: String,
	pub name: String,
	pub teacher_id: String,
	pub subject: String,
	pub students: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Block {
	pub index: u64,
	pub timestamp: String,
	pub transactions: Vec<Transaction>,
	pub previous_hash: String,
	pub hash: String,
	pub validator: String,
	pub nonce: u64,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub enum Transaction {
	AddUser(User),
	UpdateUser(User),
	DeleteUser(String),
	AddTeacher(Teacher),
	UpdateTeacher(Teacher),
	DeleteTeacher(String),
	AddStudent(Student),
	UpdateStudent(Student),
	DeleteStudent(String),
	AddGrade(Grade),
	UpdateGrade(String, Grade),
	DeleteGrade(String),
	AddClass(Class),
	UpdateClass(Class),
	DeleteClass(String),
	AddGroup(Group),
	UpdateGroup(Group),
	DeleteGroup(String),
}

#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct AppState {
	pub users: Vec<User>,
	pub teachers: Vec<Teacher>,
	pub students: Vec<Student>,
	pub grades: Vec<Grade>,
	pub classes: Vec<Class>,
	pub groups: Vec<Group>,
}

