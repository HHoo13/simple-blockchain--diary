use crate::models::*;
use crate::auth::AuthService;
use crate::blockchain::Blockchain;
use uuid::Uuid;
use anyhow::Result;

pub struct AdminService;

impl AdminService {
    pub fn create_teacher(
        username: String,
        password: String,
        name: String,
        subject: String,
        group: String,
        users: &mut Vec<User>,
        teachers: &mut Vec<Teacher>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        // Создаем пользователя
        let user = AuthService::create_user(
            username.clone(),
            password,
            name.clone(),
            UserRole::Teacher,
            None,
        )?;

        // Создаем учителя
        let teacher = Teacher {
            id: Uuid::new_v4().to_string(),
            user_id: user.id.clone(),
            subjects: vec![subject],
            groups: vec![group],
            classes: Vec::new(),
        };

        // Добавляем в блокчейн
        blockchain.add_transaction(Transaction::AddUser(user.clone()));
        blockchain.add_transaction(Transaction::AddTeacher(teacher.clone()));

        // Добавляем в локальные списки
        users.push(user.clone());
        teachers.push(teacher);

        // Добавляем как валидатора
        blockchain.add_validator(user.id);

        Ok(())
    }

    pub fn create_student(
        username: String,
        password: String,
        name: String,
        class: String,
        group: String,
        grade: u8,
        users: &mut Vec<User>,
        students: &mut Vec<Student>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        // Создаем пользователя
        let user = AuthService::create_user(
            username.clone(),
            password,
            name.clone(),
            UserRole::Student,
            None,
        )?;

        // Создаем ученика
        let student = Student {
            id: Uuid::new_v4().to_string(),
            user_id: user.id.clone(),
            class,
            group,
            grade,
        };

        // Добавляем в блокчейн
        blockchain.add_transaction(Transaction::AddUser(user.clone()));
        blockchain.add_transaction(Transaction::AddStudent(student.clone()));

        // Добавляем в локальные списки
        users.push(user);
        students.push(student);

        Ok(())
    }

    pub fn delete_teacher(
        teacher_id: &str,
        users: &mut Vec<User>,
        teachers: &mut Vec<Teacher>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        if let Some(teacher) = teachers.iter().find(|t| t.id == teacher_id) {
            let user_id = teacher.user_id.clone();
            users.retain(|u| u.id != user_id);
            teachers.retain(|t| t.id != teacher_id);
            blockchain.add_transaction(Transaction::DeleteUser(user_id.clone()));
            blockchain.add_transaction(Transaction::DeleteTeacher(teacher_id.to_string()));
            blockchain.remove_validator(&user_id);
        }

        Ok(())
    }

    pub fn delete_student(
        student_id: &str,
        users: &mut Vec<User>,
        students: &mut Vec<Student>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        if let Some(student) = students.iter().find(|s| s.id == student_id) {
            let user_id = student.user_id.clone();
            users.retain(|u| u.id != user_id);
            students.retain(|s| s.id != student_id);
            blockchain.add_transaction(Transaction::DeleteUser(user_id.clone()));
            blockchain.add_transaction(Transaction::DeleteStudent(student_id.to_string()));
        }

        Ok(())
    }

    pub fn get_teachers_by_subject<'a>(teachers: &'a [Teacher], subject: &'a str) -> Vec<&'a Teacher> {
        teachers.iter().filter(|t| t.subjects.iter().any(|s| s == subject)).collect()
    }

    pub fn get_teachers_by_group<'a>(teachers: &'a [Teacher], group: &'a str) -> Vec<&'a Teacher> {
        teachers.iter().filter(|t| t.groups.iter().any(|g| g == group)).collect()
    }

    pub fn get_students_by_class<'a>(students: &'a [Student], class: &'a str) -> Vec<&'a Student> {
        students.iter().filter(|s| s.class == class).collect()
    }

    pub fn get_students_by_group<'a>(students: &'a [Student], group: &'a str) -> Vec<&'a Student> {
        students.iter().filter(|s| s.group == group).collect()
    }

    pub fn get_students_by_grade<'a>(students: &'a [Student], grade: u8) -> Vec<&'a Student> {
        students.iter().filter(|s| s.grade == grade).collect()
    }

    pub fn create_class(
        name: String,
        grade: u8,
        teacher_id: String,
        subject: String,
        classes: &mut Vec<Class>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        let class = Class {
            id: Uuid::new_v4().to_string(),
            name,
            grade,
            teacher_id,
            subject,
            students: Vec::new(),
        };

        blockchain.add_transaction(Transaction::AddClass(class.clone()));
        classes.push(class);

        Ok(())
    }

    pub fn create_group(
        name: String,
        teacher_id: String,
        subject: String,
        groups: &mut Vec<Group>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        let group = Group {
            id: Uuid::new_v4().to_string(),
            name,
            teacher_id,
            subject,
            students: Vec::new(),
        };

        blockchain.add_transaction(Transaction::AddGroup(group.clone()));
        groups.push(group);

        Ok(())
    }
}
