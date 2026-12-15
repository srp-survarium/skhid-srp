package survarium
{
   public class Util
   {
      
      public function Util()
      {
         super();
      }
      
      public static function getTimeString(param1:int) : String
      {
         var _loc2_:int = int(param1 / 60);
         var _loc3_:int = param1 % 60;
         var _loc4_:String = _loc2_ < 10 ? "0" + _loc2_.toString() : _loc2_.toString();
         var _loc5_:String = _loc3_ < 10 ? "0" + _loc3_.toString() : _loc3_.toString();
         return _loc4_ + ":" + _loc5_;
      }
      
      public static function styledChar(param1:String, param2:String) : String
      {
         return "<" + param2 + ">" + param1 + "</" + param2 + ">";
      }
      
      public static function getIntString(param1:int) : String
      {
         var _loc2_:String = null;
         var _loc3_:Number = param1;
         if(param1 < 10000)
         {
            return String(param1);
         }
         if(param1 < 1000000)
         {
            _loc3_ = _loc3_ / 1000;
            _loc2_ = _loc3_.toString();
         }
         else
         {
            _loc3_ = _loc3_ / 1000000;
            _loc2_ = _loc3_.toString();
         }
         if(_loc3_ != int(_loc3_) && _loc2_.indexOf(".") < 3)
         {
            _loc2_ = _loc2_.substr(0,4);
         }
         else
         {
            _loc2_ = _loc2_.substr(0,3);
         }
         if(param1 < 1000000)
         {
            _loc2_ += "k";
         }
         else
         {
            _loc2_ += "m";
         }
         return _loc2_;
      }
      
      public static function getNumberString(param1:Number) : String
      {
         var _loc2_:String = null;
         var _loc3_:Number = param1;
         if(param1 < 10000)
         {
            if(_loc3_ == int(_loc3_))
            {
               return String(_loc3_);
            }
            return _loc3_.toFixed(1);
         }
         if(param1 < 1000000)
         {
            _loc3_ = _loc3_ / 1000;
            _loc2_ = _loc3_.toString();
         }
         else
         {
            _loc3_ = _loc3_ / 1000000;
            _loc2_ = _loc3_.toString();
         }
         if(_loc3_ != int(_loc3_) && _loc2_.indexOf(".") < 3)
         {
            _loc2_ = _loc2_.substr(0,4);
         }
         else
         {
            _loc2_ = _loc2_.substr(0,3);
         }
         if(param1 < 1000000)
         {
            _loc2_ += "k";
         }
         else
         {
            _loc2_ += "m";
         }
         return _loc2_;
      }
      
      public static function getHexString(param1:uint) : String
      {
         var _loc4_:int = 0;
         var _loc2_:String = param1.toString(16);
         var _loc3_:uint = uint(_loc2_.length);
         if(_loc3_ < 6)
         {
            _loc4_ = int(_loc3_);
            while(_loc4_ < 6)
            {
               _loc2_ = "0" + _loc2_;
               _loc4_++;
            }
         }
         return _loc2_;
      }
      
      public static function stringToNumber(param1:String) : Number
      {
         var _loc5_:int = 0;
         var _loc2_:String = "";
         var _loc3_:uint = uint(param1.length);
         var _loc4_:int = 0;
         while(_loc4_ < _loc3_)
         {
            _loc5_ = param1.charCodeAt(_loc4_);
            if(_loc5_ > 47 && _loc5_ < 58 || _loc5_ == 46)
            {
               _loc2_ += param1.charAt(_loc4_);
            }
            _loc4_++;
         }
         return Number(_loc2_);
      }
      
      public static function getZeroString(param1:Number, param2:uint = 2) : String
      {
         var _loc5_:int = 0;
         var _loc3_:String = param1.toString();
         var _loc4_:uint = uint(_loc3_.length);
         if(_loc4_ < param2)
         {
            _loc5_ = int(_loc4_);
            while(_loc5_ < param2)
            {
               _loc3_ = "0" + _loc3_;
               _loc5_++;
            }
         }
         return _loc3_;
      }
   }
}

