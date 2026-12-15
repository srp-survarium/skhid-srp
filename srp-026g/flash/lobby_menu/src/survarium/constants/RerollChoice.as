package survarium.constants
{
   // modifier_choosed's third value (the server's 46 08): the place of the modification taken among
   // those offered (one to three), or KEEP_OLD, the place after the third, for none
   // (srp-026g/docs/notes/reroll-keep-old.md).
   public class RerollChoice
   {

      public static const KEEP_OLD:uint = 3;

      public function RerollChoice()
      {
         super();
      }
   }
}
