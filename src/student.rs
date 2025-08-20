use crate::models::*;

pub struct StudentService;

impl StudentService {
    pub fn get_student_grades<'a>(
        student_id: &'a str,
        grades: &'a [Grade],
    ) -> Vec<&'a Grade> {
        grades.iter()
            .filter(|g| g.student_id == student_id)
            .collect()
    }

    pub fn get_grades_by_subject<'a>(
        student_id: &'a str,
        subject: &'a str,
        grades: &'a [Grade],
    ) -> Vec<&'a Grade> {
        grades.iter()
            .filter(|g| g.student_id == student_id && g.subject == subject)
            .collect()
    }

    pub fn get_average_grade_by_subject(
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

    pub fn get_overall_average_grade(
        student_id: &str,
        grades: &[Grade],
    ) -> Option<f64> {
        let student_grades: Vec<&Grade> = grades.iter()
            .filter(|g| g.student_id == student_id)
            .collect();

        if student_grades.is_empty() {
            None
        } else {
            let sum: u32 = student_grades.iter().map(|g| g.grade as u32).sum();
            Some(sum as f64 / student_grades.len() as f64)
        }
    }

    pub fn get_recent_grades<'a>(
        student_id: &'a str,
        grades: &'a [Grade],
        limit: usize,
    ) -> Vec<&'a Grade> {
        let mut student_grades: Vec<&Grade> = grades.iter()
            .filter(|g| g.student_id == student_id)
            .collect();

        // Сортируем по времени (новые сначала)
        student_grades.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        
        student_grades.into_iter().take(limit).collect()
    }

    pub fn get_grades_by_teacher<'a>(
        student_id: &'a str,
        teacher_id: &'a str,
        grades: &'a [Grade],
    ) -> Vec<&'a Grade> {
        grades.iter()
            .filter(|g| g.student_id == student_id && g.teacher_id == teacher_id)
            .collect()
    }

    pub fn get_subjects_with_grades(
        student_id: &str,
        grades: &[Grade],
    ) -> Vec<String> {
        let mut subjects: Vec<String> = grades.iter()
            .filter(|g| g.student_id == student_id)
            .map(|g| g.subject.clone())
            .collect();

        subjects.sort();
        subjects.dedup();
        subjects
    }

    pub fn get_grade_statistics(
        student_id: &str,
        grades: &[Grade],
    ) -> GradeStatistics {
        let student_grades: Vec<&Grade> = grades.iter()
            .filter(|g| g.student_id == student_id)
            .collect();

        if student_grades.is_empty() {
            return GradeStatistics {
                total_grades: 0,
                average_grade: 0.0,
                highest_grade: 0,
                lowest_grade: 0,
                grade_distribution: Vec::new(),
            };
        }

        let total_grades = student_grades.len();
        let sum: u32 = student_grades.iter().map(|g| g.grade as u32).sum();
        let average_grade = sum as f64 / total_grades as f64;
        
        let highest_grade = student_grades.iter().map(|g| g.grade).max().unwrap();
        let lowest_grade = student_grades.iter().map(|g| g.grade).min().unwrap();

        // Распределение оценок
        let mut grade_distribution = vec![0; 6]; // 0-5
        for grade in &student_grades {
            grade_distribution[grade.grade as usize] += 1;
        }

        GradeStatistics {
            total_grades,
            average_grade,
            highest_grade,
            lowest_grade,
            grade_distribution,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GradeStatistics {
    pub total_grades: usize,
    pub average_grade: f64,
    pub highest_grade: u8,
    pub lowest_grade: u8,
    pub grade_distribution: Vec<usize>,
}
