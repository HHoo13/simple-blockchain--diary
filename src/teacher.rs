use crate::models::*;
use crate::blockchain::Blockchain;
use uuid::Uuid;
use chrono::Utc;
use anyhow::Result;

pub struct TeacherService;

impl TeacherService {
    pub fn get_teacher_classes<'a>(
        teacher_id: &'a str,
        classes: &'a [Class],
    ) -> Vec<&'a Class> {
        classes.iter()
            .filter(|c| c.teacher_id == teacher_id)
            .collect()
    }

    pub fn get_teacher_groups<'a>(
        teacher_id: &'a str,
        groups: &'a [Group],
    ) -> Vec<&'a Group> {
        groups.iter()
            .filter(|g| g.teacher_id == teacher_id)
            .collect()
    }

    pub fn get_class_students<'a>(
        class_id: &'a str,
        students: &'a [Student],
        classes: &'a [Class],
    ) -> Vec<&'a Student> {
        if let Some(class) = classes.iter().find(|c| c.id == class_id) {
            students.iter()
                .filter(|s| class.students.contains(&s.id))
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn get_group_students<'a>(
        group_id: &'a str,
        students: &'a [Student],
        groups: &'a [Group],
    ) -> Vec<&'a Student> {
        if let Some(group) = groups.iter().find(|g| g.id == group_id) {
            students.iter()
                .filter(|s| group.students.contains(&s.id))
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn add_grade(
        student_id: String,
        teacher_id: String,
        subject: String,
        grade: u8,
        comment: String,
        grades: &mut Vec<Grade>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        let new_grade = Grade {
            id: Uuid::new_v4().to_string(),
            student_id,
            teacher_id,
            subject,
            grade,
            comment,
            timestamp: Utc::now().to_rfc3339(),
            created_at: Utc::now().to_rfc3339(),
        };

        blockchain.add_transaction(Transaction::AddGrade(new_grade.clone()));
        grades.push(new_grade);

        Ok(())
    }

    pub fn update_grade(
        grade_id: &str,
        new_grade: u8,
        new_comment: String,
        grades: &mut Vec<Grade>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        if let Some(grade) = grades.iter_mut().find(|g| g.id == grade_id) {
            grade.grade = new_grade;
            grade.comment = new_comment;
            grade.timestamp = Utc::now().to_rfc3339();

            blockchain.add_transaction(Transaction::UpdateGrade(grade_id.to_string(), grade.clone()));
        }

        Ok(())
    }

    pub fn delete_grade(
        grade_id: &str,
        grades: &mut Vec<Grade>,
        blockchain: &mut Blockchain,
    ) -> Result<()> {
        grades.retain(|g| g.id != grade_id);
        blockchain.add_transaction(Transaction::DeleteGrade(grade_id.to_string()));

        Ok(())
    }

    pub fn get_student_grades<'a>(
        student_id: &'a str,
        grades: &'a [Grade],
    ) -> Vec<&'a Grade> {
        grades.iter()
            .filter(|g| g.student_id == student_id)
            .collect()
    }

    pub fn get_teacher_grades<'a>(
        teacher_id: &'a str,
        grades: &'a [Grade],
    ) -> Vec<&'a Grade> {
        grades.iter()
            .filter(|g| g.teacher_id == teacher_id)
            .collect()
    }

    pub fn get_grades_by_subject<'a>(
        subject: &'a str,
        grades: &'a [Grade],
    ) -> Vec<&'a Grade> {
        grades.iter()
            .filter(|g| g.subject == subject)
            .collect()
    }

    pub fn get_student_average_grade(
        student_id: &str,
        subject: &str,
        grades: &[Grade],
    ) -> Option<f64> {
        let subject_grades: Vec<&Grade> = grades.iter()
            .filter(|g| g.student_id == student_id && g.subject == subject)
            .collect();

        if subject_grades.is_empty() {
            None
        } else {
            let sum: u32 = subject_grades.iter().map(|g| g.grade as u32).sum();
            Some(sum as f64 / subject_grades.len() as f64)
        }
    }

    pub fn can_teach_subject(
        teacher_id: &str,
        subject: &str,
        teachers: &[Teacher],
    ) -> bool {
        teachers.iter()
            .any(|t| t.id == teacher_id && t.subjects.contains(&subject.to_string()))
    }

    pub fn can_teach_class(
        teacher_id: &str,
        class_id: &str,
        classes: &[Class],
    ) -> bool {
        classes.iter()
            .any(|c| c.id == class_id && c.teacher_id == teacher_id)
    }

    pub fn can_teach_group(
        teacher_id: &str,
        group_id: &str,
        groups: &[Group],
    ) -> bool {
        groups.iter()
            .any(|g| g.id == group_id && g.teacher_id == teacher_id)
    }
}
