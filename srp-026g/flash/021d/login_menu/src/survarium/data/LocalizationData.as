package survarium.data
{
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import scaleform.clik.controls.Button;
   
   public class LocalizationData
   {
      
      private static var _data:Object;
      
      private static var _dict:Dictionary = new Dictionary(true);
      
      private static var _dict_callback:Dictionary = new Dictionary(true);
      
      public function LocalizationData()
      {
         super();
      }
      
      public static function setData(param1:Object) : void
      {
         var _loc2_:Object = null;
         _data = param1;
         for(_loc2_ in param1)
         {
            trace("LocalizationValue::",_loc2_,param1[_loc2_]);
         }
         updateFileds();
         updateCallbacks();
      }
      
      public static function getName(param1:String) : String
      {
         if(Boolean(_data) && _data[param1] != undefined)
         {
            return _data[param1];
         }
         return "#" + param1;
      }
      
      public static function addCallback(param1:Function, param2:String) : void
      {
         if(Boolean(_data))
         {
            param1(getName(param2));
         }
         else
         {
            _dict_callback[param1] = param2;
         }
      }
      
      public static function addTextField(param1:TextField, param2:String) : void
      {
         _dict[param1] = param2;
         if(Boolean(_data))
         {
            param1.text = getName(param2);
         }
      }
      
      public static function addButton(param1:Button, param2:String) : void
      {
         _dict[param1] = param2;
         if(Boolean(_data))
         {
            param1.label = getName(param2);
         }
      }
      
      protected static function updateCallbacks() : void
      {
         var _loc1_:Object = null;
         var _loc2_:Function = null;
         for(_loc1_ in _dict_callback)
         {
            _loc2_ = _loc1_ as Function;
            _loc2_(getName(_dict_callback[_loc1_]));
         }
      }
      
      protected static function updateFileds() : void
      {
         var _loc1_:Object = null;
         for(_loc1_ in _dict)
         {
            if(_loc1_ is TextField)
            {
               _loc1_.text = getName(_dict[_loc1_]);
            }
            else if(_loc1_ is Button)
            {
               _loc1_.label = getName(_dict[_loc1_]);
            }
         }
      }
   }
}

