package survarium.mission
{
   // What somebody says in a talk: one page of it, and the question it answers.
   public class MissionWords
   {
      public static const NONE:MissionWords = new MissionWords("","",1,1);

      private var _text:String;
      private var _question:String;
      private var _page:int;
      private var _pages:int;

      public function MissionWords(text:String, question:String, page:int, pages:int)
      {
         _text = text;
         _question = question;
         _page = page;
         _pages = pages;
      }

      public function get text() : String
      {
         return _text;
      }

      // "" where he answers none.
      public function get question() : String
      {
         return _question;
      }

      public function get page() : int
      {
         return _page;
      }

      public function get pages() : int
      {
         return _pages;
      }

      public function get isLast() : Boolean
      {
         return _page == _pages;
      }
   }
}
